use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
    pub detail: Option<String>,
}

impl ErrorPayload {
    pub fn new(code: &str, message: impl Into<String>, detail: Option<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
            detail,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("镜像与 DoH 全部不可达")]
    NetworkUnreachable,
    #[error("没有可用的候选 IP")]
    NoUsableIp,
    #[error("权限被拒绝或用户取消")]
    PermissionDenied,
    #[error("hosts 文件被占用或只读: {0}")]
    HostsLocked(String),
    #[error("调度注册失败: {0}")]
    ScheduleFailed(String),
    #[error("Helper 缺失或不可执行")]
    HelperMissing,
    #[error("配置解析失败")]
    ConfigCorrupt,
    #[error("配置版本高于程序支持")]
    VersionMismatch,
    #[error("内部错误: {0}")]
    Internal(String),
}

impl CoreError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NetworkUnreachable => "E1001",
            Self::NoUsableIp => "E1002",
            Self::PermissionDenied => "E1003",
            Self::HostsLocked(_) => "E1004",
            Self::ScheduleFailed(_) => "E1005",
            Self::HelperMissing => "E1006",
            Self::ConfigCorrupt => "E2001",
            Self::VersionMismatch => "E2002",
            Self::Internal(_) => "E9001",
        }
    }

    pub fn payload(&self) -> ErrorPayload {
        let detail = match self {
            Self::HostsLocked(detail) | Self::ScheduleFailed(detail) | Self::Internal(detail) => {
                Some(detail.clone())
            }
            _ => None,
        };
        ErrorPayload::new(self.code(), self.to_string(), detail)
    }
}

impl From<CoreError> for ErrorPayload {
    fn from(error: CoreError) -> Self {
        error.payload()
    }
}

pub type CoreResult<T> = Result<T, CoreError>;
