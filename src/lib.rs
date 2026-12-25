use hmac::{Hmac, Mac};
use sha1::Sha1;
use std::path::{Component, Path, PathBuf};

type HmacSha1 = Hmac<Sha1>;

/// Base32 (RFC 4648, sin padding) para secretos TOTP.
#[optimize(size)]
pub fn base32_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = String::new();
    for chunk in data.chunks(5) {
        let mut buf = [0u8; 5];
        buf[..chunk.len()].copy_from_slice(chunk);
        let n = u64::from_be_bytes([0, 0, 0, buf[0], buf[1], buf[2], buf[3], buf[4]]);
        let chars = match chunk.len() {
            1 => 2,
            2 => 4,
            3 => 5,
            4 => 7,
            _ => 8,
        };
        for i in 0..chars {
            let shift = 35 - 5 * i;
            out.push(ALPHABET[((n >> shift) & 31) as usize] as char);
        }
    }
    out
}

#[optimize(size)]
pub fn base32_decode(s: &str) -> Option<Vec<u8>> {
    let mut bits: u32 = 0;
    let mut bitlen = 0;
    let mut out = Vec::new();
    for c in s.trim().trim_end_matches('=').chars() {
        let v = match c.to_ascii_uppercase() {
            'A'..='Z' => c.to_ascii_uppercase() as u32 - 'A' as u32,
            '2'..='7' => c as u32 - '2' as u32 + 26,
            _ => return None,
        };
        bits = (bits << 5) | v;
        bitlen += 5;
        if bitlen >= 8 {
            bitlen -= 8;
            out.push((bits >> bitlen) as u8);
        }
    }
    Some(out)
}

/// Código TOTP de 6 dígitos (RFC 6238, paso 30 s, SHA-1).
pub fn totp_code(secret: &[u8], unix_time: u64) -> String {
    let counter = unix_time / 30;
    let mut mac = HmacSha1::new_from_slice(secret).expect("hmac key");
    mac.update(&counter.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = (hash[19] & 0x0f) as usize;
    let code = ((hash[offset] as u32 & 0x7f) << 24)
        | ((hash[offset + 1] as u32) << 16)
        | ((hash[offset + 2] as u32) << 8)
        | (hash[offset + 3] as u32);
    format!("{:06}", code % 1_000_000)
}

/// Verifica con ventana de ±1 paso por desfase de reloj.
pub fn totp_verify(secret_b32: &str, code: &str, unix_time: u64) -> bool {
    let Some(secret) = base32_decode(secret_b32) else { return false };
    let code = code.trim();
    if code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    [-30i64, 0, 30].iter().any(|d| {
        let t = (unix_time as i64 + d).max(0) as u64;
        totp_code(&secret, t) == code
    })
}

/// Paquete mágico Wake on LAN (6×0xFF + MAC×16).
#[optimize(size)]
pub fn wol_packet(mac: &str) -> Option<[u8; 102]> {
    let clean: String = mac.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if clean.len() != 12 {
        return None;
    }
    let mut bytes = [0u8; 6];
    for i in 0..6 {
        bytes[i] = u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).ok()?;
    }
    let mut packet = [0xffu8; 102];
    for i in 0..16 {
        packet[6 + i * 6..6 + (i + 1) * 6].copy_from_slice(&bytes);
    }
    Some(packet)
}

pub fn send_wol(mac: &str, broadcast: &str) -> std::io::Result<()> {
    let packet = wol_packet(mac)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "MAC no válida"))?;
    let ip: std::net::Ipv4Addr = broadcast.parse().map_err(|_|std::io::Error::new(std::io::ErrorKind::InvalidInput,"Broadcast no válido"))?;
    if !(ip.is_broadcast()||ip.is_private()||ip.is_loopback()){return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput,"Solo broadcast/red privada"));}
    let socket = std::net::UdpSocket::bind("0.0.0.0:0")?;
    socket.set_broadcast(true)?;
    socket.send_to(&packet, format!("{broadcast}:9"))?;
    Ok(())
}

/// Resuelve `rel` dentro de `root` impidiendo salir de la raíz (path traversal).
#[optimize(speed)]
pub fn safe_join(root: &Path, rel: &str) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    let mut path = root.clone();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(c) => path.push(c),
            Component::CurDir => {}
            _ => return None,
        }
    }
    // Si existe, canonicalizar y comprobar prefijo (symlinks incluidos).
    if let Ok(canon) = path.canonicalize() {
        if canon.starts_with(&root) {
            return Some(canon);
        }
        return None;
    }
    // No existe (subida): el padre debe estar dentro de la raíz.
    let parent = path.parent()?.canonicalize().ok()?;
    if parent.starts_with(&root) {
        Some(path)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerAction {
    Shutdown,
    Restart,
    Suspend,
    Lock,
}

impl PowerAction {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "shutdown" => Some(Self::Shutdown),
            "restart" => Some(Self::Restart),
            "suspend" => Some(Self::Suspend),
            "lock" => Some(Self::Lock),
            _ => None,
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Shutdown => "apagar",
            Self::Restart => "reiniciar",
            Self::Suspend => "suspender",
            Self::Lock => "bloquear",
        }
    }
}

/// Comando del sistema para cada acción según la plataforma.
#[optimize(size)]
pub fn power_command(action: PowerAction) -> (&'static str, Vec<&'static str>) {
    if cfg!(target_os = "windows") {
        match action {
            PowerAction::Shutdown => ("shutdown", vec!["/s", "/t", "0"]),
            PowerAction::Restart => ("shutdown", vec!["/r", "/t", "0"]),
            PowerAction::Suspend => ("rundll32", vec!["powrprof.dll,SetSuspendState", "0,1,0"]),
            PowerAction::Lock => ("rundll32", vec!["user32.dll,LockWorkStation"]),
        }
    } else if cfg!(target_os = "macos") {
        match action {
            PowerAction::Shutdown => ("osascript", vec!["-e", "tell app \"System Events\" to shut down"]),
            PowerAction::Restart => ("osascript", vec!["-e", "tell app \"System Events\" to restart"]),
            PowerAction::Suspend => ("pmset", vec!["sleepnow"]),
            PowerAction::Lock => ("pmset", vec!["displaysleepnow"]),
        }
    } else {
        match action {
            PowerAction::Shutdown => ("systemctl", vec!["poweroff"]),
            PowerAction::Restart => ("systemctl", vec!["reboot"]),
            PowerAction::Suspend => ("systemctl", vec!["suspend"]),
            PowerAction::Lock => ("loginctl", vec!["lock-session"]),
        }
    }
}

#[optimize(speed)]
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
