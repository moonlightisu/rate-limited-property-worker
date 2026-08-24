use property_queue_worker::property_jobs::{handle_job, PropertyJob};

#[tokio::test]
async fn acknowledges_completed_work_but_retains_documents_needing_review() {
    let maintenance = PropertyJob::MaintenanceRequest {
        property_id: "building-17".into(),
        request_id: "maint-1042".into(),
        summary: "Water below kitchen sink".into(),
        emergency: true,
    };
    let unsigned_document = PropertyJob::TenantDocument {
        property_id: "building-17".into(),
        tenant_id: "tenant-88".into(),
        document_id: "lease-2026".into(),
        signature_present: false,
    };

    assert!(handle_job(maintenance).await.should_ack());
    assert!(!handle_job(unsigned_document).await.should_ack());
}

