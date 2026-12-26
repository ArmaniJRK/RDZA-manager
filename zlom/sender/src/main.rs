use interprocess::local_socket::{
    prelude::*,
    GenericFilePath,
    Stream,
    ToFsName,
};
use std::io::{self, BufRead, BufReader, Write};

const SOCKET: &str =
    "/data/data/com.termux/files/home/zlom-ipc-test/zlom.sock";

fn main() -> io::Result<()> {
    let name = SOCKET.to_fs_name::<GenericFilePath>()?;
    let mut conn = BufReader::new(Stream::connect(name)?);

    for i in 1..=3 {
        writeln!(conn.get_mut(), "WIADOMOSC {i} z ZLOM")?;
        let mut response = String::new();
        conn.read_line(&mut response)?;
        println!("Odpowiedź: {}", response.trim());
    }

    Ok(())
}
