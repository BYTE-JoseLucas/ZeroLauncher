use serde::Serialize;
use thiserror::Error;

/// Structured, serializable error type for ZeroLauncher Tauri IPC commands.
/// Serializes as its human-readable message string to preserve full backwards
/// compatibility with existing frontend `catch (err)` handlers.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Nenhuma biblioteca ativa carregada.")]
    NoActiveWorkspace,

    #[error("Acesso negado: o caminho precisa estar dentro da pasta da biblioteca ativa.")]
    PathOutOfScope,

    #[error("Caminho '{0}' não existe.")]
    PathNotFound(String),

    #[error("URL externa inválida.")]
    InvalidUrl,

    #[error("Esquema de URL '{0}' não permitido. Apenas HTTP/HTTPS são aceitos.")]
    DisallowedUrlScheme(String),

    #[error("{context}: {source}")]
    Io {
        context: String,
        #[source]
        source: std::io::Error,
    },

    #[error("{0}")]
    Message(String),
}

impl AppError {
    pub fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }
}

impl From<String> for AppError {
    fn from(msg: String) -> Self {
        Self::Message(msg)
    }
}

impl From<AppError> for String {
    fn from(err: AppError) -> Self {
        err.to_string()
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_error_serializes_to_readable_string() {
        let err = AppError::DisallowedUrlScheme("javascript".to_string());
        let json = serde_json::to_string(&err).unwrap();
        assert_eq!(
            json,
            "\"Esquema de URL 'javascript' não permitido. Apenas HTTP/HTTPS são aceitos.\""
        );

        let io_err = AppError::io(
            "Erro ao abrir Explorer",
            std::io::Error::new(std::io::ErrorKind::NotFound, "missing"),
        );
        assert!(io_err.to_string().contains("Erro ao abrir Explorer"));

        let from_str: AppError = "falha custom".to_string().into();
        let back_to_str: String = from_str.into();
        assert_eq!(back_to_str, "falha custom");
    }
}
