use clap::Parser;
use serde::{Deserialize, Serialize};

#[derive(Parser)]
struct Args {
    #[arg(long, default_value = "world")]
    name: String,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
struct Message {
    greeting: String,
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("JSON: {0}")]
    Json(#[from] serde_json::Error),
}

async fn example(name: &str) -> Result<Message, Error> {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let message = Message {
        greeting: format!("hello {name}"),
    };
    let json = serde_json::to_string(&message)?;
    let _ = sender.send(json);
    tokio::time::sleep(std::time::Duration::ZERO).await;
    let json = receiver.await.expect("sender sent the message");
    Ok(serde_json::from_str(&json)?)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Error> {
    tracing_subscriber::fmt::init();
    let args = Args::parse();
    tracing::info!(?args.name, "running synthetic example");
    println!("{}", serde_json::to_string(&example(&args.name).await?)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "current_thread")]
    async fn json_round_trip() {
        assert_eq!(
            example("CI").await.unwrap(),
            Message {
                greeting: "hello CI".into()
            }
        );
    }
}
