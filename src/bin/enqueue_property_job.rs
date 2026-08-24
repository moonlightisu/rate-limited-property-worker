use property_queue_worker::{
    infrai_queue::{InfraiQueue, QueueError},
    property_jobs::PropertyJob,
};

const QUEUE_NAME: &str = "property-jobs";

#[tokio::main]
async fn main() -> Result<(), QueueError> {
    let infrai = InfraiQueue::from_env()?;
    let job = PropertyJob::MaintenanceRequest {
        property_id: "building-17".into(),
        request_id: "maint-1042".into(),
        summary: "Water is collecting below the kitchen sink".into(),
        emergency: true,
    };
    let published = infrai.publish(QUEUE_NAME, &job).await?;
    println!("published maintenance job: {published}");
    Ok(())
}
