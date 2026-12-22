use std::{process::Stdio, time::Duration};

use contrato::v1::{mensaje_de_servidor_de_batalla as de_srv, mensaje_para_proceso_de_batalla as al_proceso, BattleParticipantSnapshot, BattleServerAssignment, BattleSide, BattleTicket, MensajeDeServidorDeBatalla, MensajeParaProcesoDeBatalla, TokenParticipante};
use futures_util::{SinkExt, StreamExt};
use lanzador::marco;
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpListener};
use tokio_tungstenite::tungstenite::Message;

#[tokio::test]
async fn lan_07_un_resultado_ilegible_saca_a_los_heroes_sin_castigo() {
    let oyente = || async { TcpListener::bind("127.0.0.1:0").await.unwrap() };
    let (lanzador, motor, batallas) = (oyente().await, oyente().await, oyente().await);
    let en = |l: &TcpListener| l.local_addr().unwrap().to_string();
    let mut rele = tokio::process::Command::new(env!("CARGO_BIN_EXE_bronzeage-lanzador"))
        .args(["rele", "--batalla", "b-1", "--lanzador", &en(&lanzador)])
        .envs([("LANZADOR_PROCESO", "rele".into()), ("LANZADOR_MOTOR", en(&motor)), ("BATALLAS", format!("ws://{}", en(&batallas)))])
        .stdout(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    tokio::spawn(async move {
        let (mut s, _) = motor.accept().await.unwrap();
        assert_ne!(s.read(&mut [0; 1024]).await.unwrap(), 0);
        s.write_all(b"HTTP/1.1 200 OK\r\n\r\n{}").await.unwrap();
    });
    tokio::spawn(async move {
        let mut ws = tokio_tungstenite::accept_async(batallas.accept().await.unwrap().0).await.unwrap();
        ws.next().await.unwrap().unwrap();
        ws.send(Message::text(r#"{"resultado":"///"}"#)).await.unwrap();
        while ws.next().await.is_some() {}
    });
    let (mut s, _) = lanzador.accept().await.unwrap();
    let ticket = BattleTicket { battle_id: "b-1".into(), atacante: Some(BattleSide { participantes: vec![BattleParticipantSnapshot { heroe_id: "h-1".into(), ..Default::default() }], ..Default::default() }), ..Default::default() };
    let asignacion = BattleServerAssignment { tokens_participante: vec![TokenParticipante::default()], ..Default::default() };
    for cuerpo in [al_proceso::Cuerpo::Ticket(ticket), al_proceso::Cuerpo::Asignacion(asignacion)] {
        marco::escribir(&mut s, &MensajeParaProcesoDeBatalla { cuerpo: Some(cuerpo) }).await.unwrap();
    }
    let recibido = async {
        let mut v = Vec::new();
        while let Some(MensajeDeServidorDeBatalla { cuerpo: Some(c), .. }) = marco::leer(&mut s).await.unwrap() {
            v.push(c);
        }
        v
    };
    let v = tokio::time::timeout(Duration::from_secs(10), recibido).await.expect("el relé cierra sin esperar al plazo de la batalla");
    assert!(matches!(&v[..], [de_srv::Cuerpo::Inicio(_), de_srv::Cuerpo::Salida(x)] if x.heroe_id == "h-1" && !x.derrotado), "{v:?}");
    assert!(rele.wait().await.unwrap().success());
}
