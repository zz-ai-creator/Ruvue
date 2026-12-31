/// A Web IDL DOMException. Unknown names are preserved with code zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomException {
    name: String,
    message: String,
}

impl DomException {
    /// The Web IDL constants shared with script constructors. Retired
    /// constants have no associated exception name.
    pub const CODES: &'static [(&'static str, Option<&'static str>, u16)] = &[
        ("INDEX_SIZE_ERR", Some("IndexSizeError"), 1),
        ("DOMSTRING_SIZE_ERR", None, 2),
        ("HIERARCHY_REQUEST_ERR", Some("HierarchyRequestError"), 3),
        ("WRONG_DOCUMENT_ERR", Some("WrongDocumentError"), 4),
        ("INVALID_CHARACTER_ERR", Some("InvalidCharacterError"), 5),
        ("NO_DATA_ALLOWED_ERR", None, 6),
        (
            "NO_MODIFICATION_ALLOWED_ERR",
            Some("NoModificationAllowedError"),
            7,
        ),
        ("NOT_FOUND_ERR", Some("NotFoundError"), 8),
        ("NOT_SUPPORTED_ERR", Some("NotSupportedError"), 9),
        ("INUSE_ATTRIBUTE_ERR", Some("InUseAttributeError"), 10),
        ("INVALID_STATE_ERR", Some("InvalidStateError"), 11),
        ("SYNTAX_ERR", Some("SyntaxError"), 12),
        (
            "INVALID_MODIFICATION_ERR",
            Some("InvalidModificationError"),
            13,
        ),
        ("NAMESPACE_ERR", Some("NamespaceError"), 14),
        ("INVALID_ACCESS_ERR", Some("InvalidAccessError"), 15),
        ("VALIDATION_ERR", None, 16),
        ("TYPE_MISMATCH_ERR", Some("TypeMismatchError"), 17),
        ("SECURITY_ERR", Some("SecurityError"), 18),
        ("NETWORK_ERR", Some("NetworkError"), 19),
        ("ABORT_ERR", Some("AbortError"), 20),
        ("URL_MISMATCH_ERR", Some("URLMismatchError"), 21),
        ("QUOTA_EXCEEDED_ERR", Some("QuotaExceededError"), 22),
        ("TIMEOUT_ERR", Some("TimeoutError"), 23),
        ("INVALID_NODE_TYPE_ERR", Some("InvalidNodeTypeError"), 24),
        ("DATA_CLONE_ERR", Some("DataCloneError"), 25),
    ];

    pub fn new(message: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            message: message.into(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn message(&self) -> &str {
        &self.message
    }
    pub fn code(&self) -> u16 {
        Self::CODES
            .iter()
            .find(|(_, name, _)| *name == Some(self.name()))
            .map_or(0, |row| row.2)
    }
}

impl Default for DomException {
    fn default() -> Self {
        Self::new("", "Error")
    }
}

impl std::fmt::Display for DomException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())?;
        if !self.name.is_empty() && !self.message.is_empty() {
            f.write_str(": ")?;
        }
        f.write_str(self.message())
    }
}

impl std::error::Error for DomException {}
