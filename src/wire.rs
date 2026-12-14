use serde_json::{Value, json};
use std::io::{self, Read, Write};
pub const REQUEST: usize = 64 * 1024;
pub const RESPONSE: usize = 2 * 1024 * 1024;
pub const VERSION: u64 = 1;
fn bad() -> io::Error {
    io::Error::other("Invalid Mnemis message")
}
pub fn receive(mut r: impl Read, max: usize) -> io::Result<Value> {
    let mut header = [0; 4];
    r.read_exact(&mut header)?;
    let size = u32::from_le_bytes(header) as usize;
    if size == 0 || size > max {
        return Err(bad());
    }
    let mut bytes = vec![0; size];
    r.read_exact(&mut bytes)?;
    let msg: Value = serde_json::from_slice(&bytes)?;
    if msg["version"] != VERSION || msg["requestId"].as_u64().is_none() {
        return Err(bad());
    }
    Ok(msg)
}
pub fn send(mut w: impl Write, msg: &Value, max: usize) -> io::Result<()> {
    let bytes = serde_json::to_vec(msg)?;
    if bytes.len() > max {
        return Err(bad());
    }
    w.write_all(&(bytes.len() as u32).to_le_bytes())?;
    w.write_all(&bytes)?;
    w.flush()
}
pub fn packet(id: u64, session: &str, payload: Value) -> Value {
    json!({"version":VERSION,"requestId":id,"session":session,"payload":payload})
}
pub fn verify(msg: &Value, id: u64, session: &str) -> io::Result<()> {
    if msg["requestId"] != id || msg["session"] != session {
        return Err(bad());
    }
    Ok(())
}
pub fn failure(code: &str, message: &str) -> Value {
    json!({"code": code, "error": message})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_stale_and_truncated_messages() {
        let mut bytes = vec![];
        let mut msg = packet(7, "test", json!({}));
        send(&mut bytes, &msg, REQUEST).unwrap();
        assert_eq!(receive(bytes.as_slice(), REQUEST).unwrap(), msg);
        assert!(receive(&bytes[..bytes.len() - 1], REQUEST).is_err());
        assert!(receive(u32::MAX.to_le_bytes().as_slice(), RESPONSE).is_err());
        assert!(verify(&msg, 6, "test").is_err());
        assert!(verify(&msg, 7, "old").is_err());
        msg["version"] = json!(0);
        bytes.clear();
        send(&mut bytes, &msg, REQUEST).unwrap();
        assert!(receive(bytes.as_slice(), REQUEST).is_err());
        assert!(send(Vec::new(), &msg, 2).is_err());
    }
    #[test]
    fn failures_carry_codes_and_messages() {
        let value = failure("CONNECTION_LOST", "Lost connection");
        assert_eq!(value["code"], "CONNECTION_LOST");
        assert_eq!(value["error"], "Lost connection");
    }
}
