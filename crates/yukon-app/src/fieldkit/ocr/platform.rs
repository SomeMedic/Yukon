use crate::fieldkit::ocr::Reader;
use yukon_ui::i18n::t;

pub(crate) fn reader() -> Result<Reader, &'static str> {
    Err(t("On-device text recognition requires macOS."))
}
