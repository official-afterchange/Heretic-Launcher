// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Interrogation d'un serveur Minecraft (« Server List Ping ») pour afficher
// dans l'interface s'il est en ligne, combien de joueurs sont connectés et la latence.
//
// Le protocole est le même que celui utilisé par la liste des serveurs du jeu :
// on ouvre une connexion TCP, on envoie des « paquets » binaires et on lit la réponse.
// Doc : https://minecraft.wiki/w/Java_Edition_protocol/Server_List_Ping

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
// Traits qui ajoutent les méthodes asynchrones de lecture/écriture (`read_u8`, `write_all`…).
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

/// Résultat envoyé à l'interface.
#[derive(Serialize)]
pub struct ServerStatus {
    pub online: bool,
    pub players_online: u32,
    pub players_max: u32,
    /// Temps d'aller-retour en millisecondes.
    pub ping_ms: u64,
}

/// Partie utile du JSON renvoyé par le serveur
/// (il contient aussi la description/MOTD, la version, l'icône… qu'on ignore).
#[derive(Deserialize)]
pub struct StatusJson {
    players: PlayersJson,
}

#[derive(Deserialize)]
struct PlayersJson {
    online: u32,
    max: u32,
}

/// Écrit un « VarInt » : format d'entier à taille variable du protocole Minecraft.
/// Chaque octet porte 7 bits de la valeur ; le 8e bit (0x80) indique « il reste des octets ».
/// Ex. 300 → [0xAC, 0x02].
fn write_varint(buf: &mut Vec<u8>, mut v: u32) {
    loop {
        // Les 7 bits de poids faible.
        let mut b = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            // Il reste des bits à écrire : on active le bit de continuation.
            b |= 0x80;
        }
        buf.push(b);
        if v == 0 {
            break;
        }
    }
}

/// Lit un VarInt depuis la connexion (au maximum 5 octets pour un entier 32 bits).
async fn read_varint(s: &mut TcpStream) -> Result<u32, String> {
    let mut result = 0u32;
    for i in 0..5 {
        let b = s.read_u8().await.map_err(|e| e.to_string())?;
        // Place les 7 bits lus à la bonne position.
        result |= ((b & 0x7F) as u32) << (7 * i);
        // Bit de continuation à 0 : c'était le dernier octet.
        if b & 0x80 == 0 {
            return Ok(result);
        }
    }
    Err("VarInt trop long".into())
}

/// Envoie un paquet : sa longueur (VarInt) suivie de son contenu.
async fn send_packet(s: &mut TcpStream, payload: &[u8]) -> Result<(), String> {
    let mut out = Vec::new();
    write_varint(&mut out, payload.len() as u32);
    out.extend_from_slice(payload);
    s.write_all(&out).await.map_err(|e| e.to_string())
}

/// Effectue l'échange complet avec le serveur et renvoie son statut.
async fn query(host: &str, port: u16) -> Result<ServerStatus, String> {
    let mut stream = TcpStream::connect((host, port))
        .await
        .map_err(|e| e.to_string())?;

    // 1. Handshake (id 0x00, état suivant = 1 : status)
    let mut hs = Vec::new();
    write_varint(&mut hs, 0x00);
    write_varint(&mut hs, 0); // version de protocole (0 accepté pour le status)
    // Adresse du serveur : longueur puis texte.
    write_varint(&mut hs, host.len() as u32);
    hs.extend_from_slice(host.as_bytes());
    // Port sur 2 octets, ordre « big-endian » (octet de poids fort en premier).
    hs.extend_from_slice(&port.to_be_bytes());
    // État suivant : 1 = on veut le statut (2 serait « se connecter pour jouer »).
    write_varint(&mut hs, 1);
    send_packet(&mut stream, &hs).await?;

    // 2. Status request (id 0x00, sans données)
    send_packet(&mut stream, &[0x00]).await?;

    // 3. Réponse : longueur, id, longueur du JSON, JSON
    let _packet_len = read_varint(&mut stream).await?;
    let _packet_id = read_varint(&mut stream).await?;
    let json_len = read_varint(&mut stream).await? as usize;
    let mut json = vec![0u8; json_len];
    // `read_exact` attend d'avoir reçu exactement `json_len` octets.
    stream
        .read_exact(&mut json)
        .await
        .map_err(|e| e.to_string())?;
    let status: StatusJson = serde_json::from_slice(&json).map_err(|e| e.to_string())?;

    // 4. Ping (id 0x01 + un i64 arbitraire), on mesure l'aller-retour
    let mut ping = Vec::new();
    write_varint(&mut ping, 0x01);
    ping.extend_from_slice(&0i64.to_be_bytes());
    let start = Instant::now();
    send_packet(&mut stream, &ping).await?;
    // Le serveur répond « pong » avec le même nombre.
    let _len = read_varint(&mut stream).await?;
    let mut pong = vec![0u8; 9]; // id (1 octet) + i64
    stream
        .read_exact(&mut pong)
        .await
        .map_err(|e| e.to_string())?;
    let ping_ms = start.elapsed().as_millis() as u64;

    Ok(ServerStatus {
        online: true,
        players_online: status.players.online,
        players_max: status.players.max,
        ping_ms,
    })
}

/// Découpe une adresse en (hôte, port). Formats acceptés :
/// - `play.exemple.fr` ou `1.2.3.4`        → port 25565 par défaut
/// - `play.exemple.fr:25570`               → port explicite
/// - `[2001:db8::1]:25565`                 → IPv6 entre crochets avec port
/// - `2001:db8::1`                         → IPv6 sans port (plusieurs « : »)
fn parse_server_address(address: &str) -> Result<(String, u16), String> {
    let address = address.trim();
    // IPv6 entre crochets.
    if let Some(bracketed) = address.strip_prefix('[') {
        let (host, suffix) = bracketed
            .split_once(']')
            .ok_or_else(|| "Adresse IPv6 invalide".to_string())?;
        if host.is_empty() {
            return Err("Adresse serveur vide".into());
        }
        // Après « ] » : soit rien (port par défaut), soit « :port ».
        let port = match suffix.strip_prefix(':') {
            Some(port) => port.parse::<u16>().map_err(|_| "Port invalide")?,
            None if suffix.is_empty() => 25565,
            None => return Err("Adresse IPv6 invalide".into()),
        };
        if port == 0 {
            return Err("Port invalide".into());
        }
        return Ok((host.to_owned(), port));
    }

    // Plusieurs « : » sans crochets = IPv6 brute, on ne peut pas y préciser de port.
    let colon_count = address.matches(':').count();
    if colon_count > 1 {
        return Ok((address.to_owned(), 25565));
    }
    // Un seul « : » → hôte:port.
    if let Some((host, port)) = address.rsplit_once(':') {
        if host.is_empty() {
            return Err("Adresse serveur vide".into());
        }
        let port = port.parse::<u16>().map_err(|_| "Port invalide")?;
        if port == 0 {
            return Err("Port invalide".into());
        }
        return Ok((host.to_owned(), port));
    }
    // Pas de port : on refuse une adresse vide ou contenant des espaces.
    if address.is_empty() || address.bytes().any(|byte| byte.is_ascii_whitespace()) {
        return Err("Adresse serveur invalide".into());
    }
    Ok((address.to_owned(), 25565))
}

/// Commande appelée par l'interface (hook `useServerStatus`) pour afficher le statut.
#[tauri::command]
pub async fn get_server_status(address: String) -> Result<ServerStatus, String> {
    let (host, port) = parse_server_address(&address)?;

    // Timeout de 5 s, et un serveur injoignable = "offline" plutôt qu'une erreur
    match timeout(Duration::from_secs(5), query(&host, port)).await {
        // Réponse obtenue dans les temps.
        Ok(Ok(status)) => Ok(status),
        // Délai dépassé OU erreur de connexion : serveur considéré hors ligne.
        _ => Ok(ServerStatus {
            online: false,
            players_online: 0,
            players_max: 0,
            ping_ms: 0,
        }),
    }
}

// Tests unitaires du découpage d'adresse (`cargo test`).
#[cfg(test)]
mod tests {
    use super::parse_server_address;

    #[test]
    fn parses_ipv4_with_port() {
        assert_eq!(
            parse_server_address("185.146.193.136:38742").unwrap(),
            ("185.146.193.136".into(), 38742)
        );
    }

    #[test]
    fn parses_bracketed_ipv6_with_port() {
        assert_eq!(
            parse_server_address("[2001:db8::1]:25565").unwrap(),
            ("2001:db8::1".into(), 25565)
        );
    }

    #[test]
    fn parses_ipv6_without_port() {
        assert_eq!(
            parse_server_address("2001:db8::1").unwrap(),
            ("2001:db8::1".into(), 25565)
        );
    }
}
