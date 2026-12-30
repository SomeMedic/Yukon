use crate::fieldkit::ocr::Reader;
use objc2::rc::{Allocated, Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{msg_send, sel};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSError, NSString};

#[link(name = "Vision", kind = "framework")]
unsafe extern "C" {}

fn languages(request: &AnyObject) {
    unsafe {
        let supported: bool = msg_send![request, respondsToSelector: sel!(supportedRecognitionLanguagesAndReturnError:)];
        if !supported {
            return;
        }
        let available: Option<Retained<NSArray<NSString>>> = msg_send![request, supportedRecognitionLanguagesAndReturnError: std::ptr::null_mut::<*mut NSError>()];
        if let Some(available) = available {
            let priority = ["ru-RU", "en-US"].map(NSString::from_str);
            let tags = priority
                .iter()
                .filter(|tag| available.containsObject(tag))
                .map(|tag| &**tag)
                .collect::<Vec<_>>();
            if !tags.is_empty() {
                let _: () =
                    msg_send![request, setRecognitionLanguages: &*NSArray::from_slice(&tags)];
            }
        }
        let detects: bool =
            msg_send![request, respondsToSelector: sel!(setAutomaticallyDetectsLanguage:)];
        if detects {
            let _: () = msg_send![request, setAutomaticallyDetectsLanguage: true];
        }
    }
}

pub(crate) fn reader() -> Result<Reader, &'static str> {
    Ok(read)
}

fn read(png: &[u8]) -> Option<String> {
    autoreleasepool(|_| unsafe {
        let class = AnyClass::get(c"VNRecognizeTextRequest")?;
        let request: Retained<AnyObject> = msg_send![class, new];
        languages(&request);
        let class = AnyClass::get(c"VNImageRequestHandler")?;
        let handler: Allocated<AnyObject> = msg_send![class, alloc];
        let data = NSData::with_bytes(png);
        let options = NSDictionary::<NSString, AnyObject>::new();
        let handler: Option<Retained<AnyObject>> =
            msg_send![handler, initWithData: &*data, options: &*options];
        let requests = NSArray::from_slice(&[&*request]);
        let ok: bool = msg_send![&*handler?, performRequests: &*requests, error: std::ptr::null_mut::<*mut NSError>()];
        if !ok {
            return None;
        }
        let results: Option<Retained<NSArray<AnyObject>>> = msg_send![&*request, results];
        let mut output = String::new();
        for observation in results?.iter() {
            let candidates: Retained<NSArray<AnyObject>> =
                msg_send![&*observation, topCandidates: 1usize];
            if let Some(best) = candidates.firstObject() {
                let text: Retained<NSString> = msg_send![&*best, string];
                let line = text.to_string();
                let line = line.trim();
                if !line.is_empty() {
                    if !output.is_empty() {
                        output.push('\n');
                    }
                    output.push_str(line);
                }
            }
        }
        Some(output)
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn recognizes_english_and_russian_in_one_synthetic_frame() {
        let reader = super::reader().unwrap();
        let text = reader(include_bytes!("sample.png")).unwrap();
        assert_eq!(text, "Yukon Browser\nПривет мир");
    }
}
