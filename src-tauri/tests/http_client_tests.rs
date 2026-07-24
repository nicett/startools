use std::time::Duration;

use startools_lib::http_client::build_bounded_http_client;
use tokio::net::TcpListener;

#[tokio::test]
async fn bounded_http_client_times_out_stalled_response() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (_stream, _) = listener.accept().await.unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
    });
    let client = build_bounded_http_client(
        Some("startools-timeout-test"),
        Duration::from_millis(50),
        Duration::from_millis(75),
    )
    .unwrap();

    let error = client
        .get(format!("http://{address}/stalled"))
        .send()
        .await
        .unwrap_err();

    assert!(error.is_timeout());
    server.abort();
}
