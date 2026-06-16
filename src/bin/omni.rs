#[tokio::main]
async fn main() -> anyhow::Result<()> {
    omnigent_rs::run_cli().await
}
