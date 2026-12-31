//! Placeholder unit tests for the M0 skeleton (ASCII error surface + limits).

use legado_doc::{DocError, Document, OpenOptions, RenderRequest};

#[test]
fn errors_are_ascii_and_invalid_input_does_not_panic() {
    let err = Document::open_bytes(b"not a document".to_vec(), &OpenOptions::default())
        .expect_err("garbage must fail");
    assert!(matches!(err, DocError::InvalidFormat(_)));
    assert!(err.to_string().is_ascii(), "device eips needs ASCII: {err}");
    assert!(DocError::PasswordRequired.to_string().is_ascii());
    assert!(DocError::Unsupported("backend").to_string().is_ascii());
    let oversized = vec![0u8; legado_doc::MAX_DOC_BYTES + 1];
    let err = Document::open_bytes(oversized, &OpenOptions::default()).expect_err("over limit");
    assert!(matches!(err, DocError::Limit(_)));
}

#[test]
fn pdf_container_errors_are_unified_and_ascii() {
    let err = Document::open_bytes(b"%PDF-1.7\n...".to_vec(), &OpenOptions::default())
        .expect_err("broken PDF must fail");
    assert!(matches!(err, DocError::InvalidFormat(_)));
    assert!(err.to_string().is_ascii(), "device eips needs ASCII: {err}");
    let req = RenderRequest::for_page(0, 7000, 10_000);
    let (w, h) = req.clamped().unwrap();
    assert_eq!(w, legado_doc::MAX_RENDER_SIDE);
    assert_eq!(h, legado_doc::MAX_RENDER_SIDE);
    let req0 = RenderRequest::for_page(0, 0, 0);
    assert!(matches!(req0.clamped(), Err(DocError::Limit(_))));
}

#[test]
fn document_is_send_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Document>();
}
