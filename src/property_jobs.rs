use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "job_type", rename_all = "snake_case")]
pub enum PropertyJob {
    MaintenanceRequest {
        property_id: String,
        request_id: String,
        summary: String,
        emergency: bool,
    },
    TenantDocument {
        property_id: String,
        tenant_id: String,
        document_id: String,
        signature_present: bool,
    },
    InspectionReminder {
        property_id: String,
        inspection_id: String,
        due_date: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobDecision {
    Completed { observation: String },
    NeedsReview { observation: String },
}

impl JobDecision {
    pub fn should_ack(&self) -> bool {
        matches!(self, Self::Completed { .. })
    }

    pub fn observation(&self) -> &str {
        match self {
            Self::Completed { observation } | Self::NeedsReview { observation } => observation,
        }
    }
}

pub async fn handle_job(job: PropertyJob) -> JobDecision {
    match job {
        PropertyJob::MaintenanceRequest {
            request_id,
            emergency,
            ..
        } => JobDecision::Completed {
            observation: format!(
                "maintenance request {request_id} routed to {} dispatch",
                if emergency { "priority" } else { "standard" }
            ),
        },
        PropertyJob::TenantDocument {
            document_id,
            signature_present: true,
            ..
        } => JobDecision::Completed {
            observation: format!("tenant document {document_id} accepted"),
        },
        PropertyJob::TenantDocument {
            document_id,
            signature_present: false,
            ..
        } => JobDecision::NeedsReview {
            observation: format!("tenant document {document_id} needs a signature"),
        },
        PropertyJob::InspectionReminder {
            inspection_id,
            due_date,
            ..
        } => JobDecision::Completed {
            observation: format!("inspection {inspection_id} reminder scheduled for {due_date}"),
        },
    }
}

