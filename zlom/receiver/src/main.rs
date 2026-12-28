use interprocess::local_socket::{
    GenericFilePath, ListenerOptions, ToFsName,
    tokio::{Stream, prelude::*},
};
use interprocess::os::unix::local_socket::ListenerOptionsExt;
use std::env;
use std::fs::File;
use std::io::{self, Read};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Semaphore;
use tokio::time::{Duration, timeout};
use zlom_protocol::{Message, MessageStatus, MessageType, SessionFrame};
use zlom_security::{Authenticator, EndpointRole, SecretKey, SessionCipher, load_key_file};

const SOCKET: &str = "/data/data/com.termux/files/home/zlom-ipc-test/zlom.sock";
const MAX_FRAME: usize = 1024 * 1024;
const AEAD_OVERHEAD: usize = 16;
const SEQUENCE_HEADER: usize = 8;

fn load_key() -> io::Result<SecretKey> {
    let path = env::var("ZLOM_IPC_KEY").unwrap_or_else(|_| {
        format!(
            "{}/.config/zlom/ipc.key",
            env::var("HOME").unwrap_or_default()
        )
    });
    load_key_file(path)
}

fn generate_nonce() -> io::Result<[u8; 32]> {
    let mut nonce = [0u8; 32];
    File::open("/dev/urandom")?.read_exact(&mut nonce)?;

    if nonce == [0u8; 32] {
        return Err(io::Error::other("Generator zwrócił zerowy nonce"));
    }

    Ok(nonce)
}

// Handshake jest uwierzytelniony HMAC.
// Ta funkcja nie służy do przesyłania danych po ustanowieniu sesji.
async fn send_handshake_frame(
    conn: &mut Stream,
    auth: &Authenticator,
    frame: &SessionFrame,
) -> io::Result<()> {
    let payload = frame
        .encode()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    if payload.is_empty() || payload.len() > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Nieprawidłowy rozmiar ramki handshake",
        ));
    }

    let signature = auth.sign(&payload);

    conn.write_all(&(payload.len() as u32).to_be_bytes())
        .await?;
    conn.write_all(&payload).await?;
    conn.write_all(&signature).await?;
    conn.flush().await
}

async fn receive_handshake_frame(
    conn: &mut Stream,
    auth: &Authenticator,
) -> io::Result<SessionFrame> {
    let mut len_buf = [0u8; 4];
    conn.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;

    if len == 0 || len > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Nieprawidłowa długość ramki uwierzytelniającej",
        ));
    }

    let mut payload = vec![0u8; len];
    conn.read_exact(&mut payload).await?;

    let mut signature = [0u8; 32];
    conn.read_exact(&mut signature).await?;

    if !auth.verify(&payload, &signature) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Nieprawidłowy dowód HMAC Sendera",
        ));
    }

    SessionFrame::decode(&payload).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

async fn send_secure_frame(
    conn: &mut Stream,
    cipher: &SessionCipher,
    frame: &SessionFrame,
) -> io::Result<()> {
    let plaintext = frame
        .encode()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    if plaintext.is_empty() || plaintext.len() > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Nieprawidłowy rozmiar wiadomości",
        ));
    }

    let ciphertext = cipher
        .seal(frame.sequence, &plaintext)
        .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;

    let wire_len = SEQUENCE_HEADER + ciphertext.len();

    if wire_len > MAX_FRAME + SEQUENCE_HEADER + AEAD_OVERHEAD {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Zaszyfrowana ramka przekracza limit",
        ));
    }

    conn.write_all(&(wire_len as u32).to_be_bytes()).await?;
    conn.write_all(&frame.sequence.to_be_bytes()).await?;
    conn.write_all(&ciphertext).await?;
    conn.flush().await
}

async fn receive_secure_frame(
    conn: &mut Stream,
    cipher: &SessionCipher,
) -> io::Result<Option<SessionFrame>> {
    let mut len_buf = [0u8; 4];

    let first = conn.read(&mut len_buf[..1]).await?;
    if first == 0 {
        return Ok(None);
    }

    conn.read_exact(&mut len_buf[1..]).await?;

    let len = u32::from_be_bytes(len_buf) as usize;

    if len < SEQUENCE_HEADER + AEAD_OVERHEAD || len > MAX_FRAME + SEQUENCE_HEADER + AEAD_OVERHEAD {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Nieprawidłowa długość zaszyfrowanej ramki",
        ));
    }

    let mut wire = vec![0u8; len];
    conn.read_exact(&mut wire).await?;

    let sequence = u64::from_be_bytes(
        wire[..SEQUENCE_HEADER]
            .try_into()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Błędna sekwencja"))?,
    );

    let plaintext = cipher
        .open(sequence, &wire[SEQUENCE_HEADER..])
        .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;

    let frame = SessionFrame::decode(&plaintext)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    if frame.sequence != sequence {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Sekwencja ramki nie zgadza się z nagłówkiem",
        ));
    }

    Ok(Some(frame))
}

async fn handle_connection(
    mut conn: Stream,
    connection_id: usize,
    master_key: Arc<SecretKey>,
) -> io::Result<()> {
    let auth = Authenticator::new(master_key.as_ref().to_vec())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;

    let nonce = generate_nonce()?;

    let challenge = SessionFrame {
        session_nonce: nonce,
        sequence: 0,
        message: Message {
            task_id: format!("session-{connection_id}"),
            sender: "ZLOM-RECEIVER".into(),
            target: "ZLOM-SENDER".into(),
            message_type: MessageType::Event,
            payload: b"SESSION_CHALLENGE".to_vec(),
            status: MessageStatus::Pending,
        },
    };

    // Wyzwanie pozostaje uwierzytelnione HMAC.
    timeout(
        Duration::from_secs(10),
        send_handshake_frame(&mut conn, &auth, &challenge),
    )
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "Timeout wysyłania handshake"))??;

    // Sender musi udowodnić znajomość wspólnego klucza.
    let proof = timeout(
        Duration::from_secs(10),
        receive_handshake_frame(&mut conn, &auth),
    )
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "Timeout odbierania handshake"))??;

    if proof.sequence != 0
        || proof.session_nonce != nonce
        || proof.message.task_id != challenge.message.task_id
        || proof.message.sender != "ZLOM-SENDER"
        || proof.message.target != "ZLOM-RECEIVER"
        || proof.message.message_type != MessageType::Response
        || proof.message.payload != b"SESSION_AUTH"
        || proof.message.status != MessageStatus::Pending
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Nieprawidłowe uwierzytelnienie Sendera",
        ));
    }

    println!("[#{connection_id}] Wzajemne uwierzytelnienie HMAC poprawne.");

    // Od tego miejsca wszystkie ramki są szyfrowane AEAD.
    let cipher = SessionCipher::new(
        master_key.as_ref().as_slice(),
        &nonce,
        EndpointRole::Receiver,
    )
    .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;

    let mut expected_sequence = 1u64;
    let mut count = 0usize;

    loop {
        let received = timeout(
            Duration::from_secs(30),
            receive_secure_frame(&mut conn, &cipher),
        )
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "Timeout odbierania ramki"))??;

        let Some(frame) = received else {
            break;
        };

        if frame.session_nonce != nonce {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Nonce sesji nie pasuje",
            ));
        }

        if frame.sequence != expected_sequence {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "Odrzucono sekwencję: oczekiwano {expected_sequence}, otrzymano {}",
                    frame.sequence
                ),
            ));
        }

        let message = frame.message;

        if message.sender != "ZLOM-SENDER"
            || message.target != "ZLOM-RECEIVER"
            || message.message_type != MessageType::Data
            || message.status != MessageStatus::Pending
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Nieprawidłowe pola wiadomości",
            ));
        }

        count += 1;

        println!(
            "[#{connection_id}] Odszyfrowana sekwencja {}: {}",
            frame.sequence,
            String::from_utf8_lossy(&message.payload)
        );

        let response = SessionFrame {
            session_nonce: nonce,
            sequence: expected_sequence,
            message: Message {
                task_id: message.task_id,
                sender: "ZLOM-RECEIVER".into(),
                target: "ZLOM-SENDER".into(),
                message_type: MessageType::Response,
                payload: format!("ACK #{connection_id}.{}: odebrano", expected_sequence)
                    .into_bytes(),
                status: MessageStatus::Completed,
            },
        };

        // ACK również jest szyfrowany.
        timeout(
            Duration::from_secs(30),
            send_secure_frame(&mut conn, &cipher, &response),
        )
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "Timeout wysyłania ACK"))??;

        expected_sequence = expected_sequence.checked_add(1).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "Wyczerpano licznik sekwencji")
        })?;
    }

    println!("Połączenie #{connection_id} zakończone. Wiadomości: {count}");

    Ok(())
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let master_key = Arc::new(load_key()?);
    let name = SOCKET.to_fs_name::<GenericFilePath>()?;
    let listener = ListenerOptions::new()
        .name(name)
        .reclaim_name(false)
        .mode(0o600)
        .create_tokio()?;

    println!("RECEIVER: HMAC handshake + ChaCha20-Poly1305 AEAD aktywne.");

    let mut connection_id = 0usize;
    let semaphore = Arc::new(Semaphore::new(32));

    loop {
        let permit = Arc::clone(&semaphore)
            .acquire_owned()
            .await
            .map_err(|_| io::Error::other("Semafor połączeń został zamknięty"))?;

        let conn = listener.accept().await?;
        connection_id += 1;

        let id = connection_id;
        let key = Arc::clone(&master_key);

        println!("Nowe połączenie: #{id}");

        tokio::spawn(async move {
            let _permit = permit;

            if let Err(error) = handle_connection(conn, id, key).await {
                eprintln!("Odrzucono lub przerwano połączenie #{id}: {error}");
            }
        });
    }
}
