use property_queue_worker::{
    infrai_queue::{InfraiQueue, QueueError},
    property_jobs::{handle_job, PropertyJob},
};
use serde::Deserialize;
use std::{env, sync::Arc, time::Duration};
use thiserror::Error;
use tokio::{sync::Semaphore, task::JoinSet};

const QUEUE_NAME: &str = "property-jobs";

#[derive(Debug, Deserialize)]
struct Message {
    message_id: String,
    payload: PropertyJob,
}

#[derive(Debug, Deserialize)]
struct Batch {
    #[serde(default)]
    items: Vec<Message>,
}

#[derive(Debug, Error)]
enum WorkerError {
    #[error(transparent)]
    Queue(#[from] QueueError),
    #[error("worker task could not be joined: {0}")]
    Join(#[from] tokio::task::JoinError),
}

#[tokio::main]
async fn main() -> Result<(), WorkerError> {
    let concurrency = read_setting("WORKER_CONCURRENCY", 4);
    let starts_per_second = read_setting("WORKER_RATE_PER_SECOND", 2);
    let queue = Arc::new(InfraiQueue::from_env()?);
    let slots = Arc::new(Semaphore::new(concurrency));
    let mut starts = tokio::time::interval(Duration::from_secs_f64(
        1.0 / starts_per_second as f64,
    ));

    queue.create(QUEUE_NAME).await?;
    eprintln!("property worker ready: concurrency={concurrency} rate={starts_per_second}/s");

    loop {
        // Recommended call shape: infrai.queue.consume({queue, max_messages, visibility_timeout}).
        let batch: Batch = queue.consume(QUEUE_NAME, concurrency as u16, 60).await?;
        if batch.items.is_empty() {
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        }

        let mut tasks = JoinSet::new();
        for message in batch.items {
            starts.tick().await;
            let permit = Arc::clone(&slots).acquire_owned().await.expect("semaphore open");
            let queue = Arc::clone(&queue);
            tasks.spawn(async move {
                let _permit = permit;
                let decision = handle_job(message.payload).await;
                println!("message={} {}", message.message_id, decision.observation());
                if decision.should_ack() {
                    queue.ack(QUEUE_NAME, &message.message_id).await?;
                }
                Ok::<(), QueueError>(())
            });
        }
        while let Some(result) = tasks.join_next().await {
            result??;
        }
    }
}

fn read_setting(name: &str, default: usize) -> usize {
    env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .filter(|value| *value > 0)
        .unwrap_or(default)
}
