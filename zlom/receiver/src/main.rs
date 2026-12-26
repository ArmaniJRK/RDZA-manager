use interprocess::local_socket::{
    tokio::{prelude::*, Stream},
    GenericFilePath,
    ListenerOptions,
    ToFsName,
};
use std::io;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const SOCKET: &str =
    "/data/data/com.termux/files/home/zlom-ipc-test/zlom.sock";

async fn handle_connection(
    conn: Stream,
    connection_id: usize,
) -> io::Result<()> {
    let mut conn = BufReader::new(conn);
    let mut message = String::new();
    let mut count = 0;

    while conn.read_line(&mut message).await? > 0 {
        count += 1;

        println!(
            "[#{connection_id}] Wiadomość {count}: {}",
            message.trim()
        );

        let response =
            format!("ACK #{connection_id}.{count}: odebrano\n");

        conn.get_mut()
            .write_all(response.as_bytes())
            .await?;

        message.clear();
    }

    println!(
        "Połączenie #{connection_id} zakończone. Wiadomości: {count}"
    );

    Ok(())
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let name = SOCKET.to_fs_name::<GenericFilePath>()?;
    let listener = ListenerOptions::new()
        .name(name)
        .create_tokio()?;

    println!("RECEIVER: tryb Tokio, oczekuję na nadawców...");

    let mut connection_id = 0;

    loop {
        let conn = listener.accept().await?;
        connection_id += 1;

        let id = connection_id;
        println!("Nowe połączenie: #{id}");

        tokio::spawn(async move {
            if let Err(error) = handle_connection(conn, id).await {
                eprintln!("Błąd połączenia #{id}: {error}");
            }
        });
    }
}
