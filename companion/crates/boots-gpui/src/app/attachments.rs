//! Images and files the user adds to a message.

use super::*;

pub(super) const MAX_IMAGES_PER_MESSAGE: usize = 4;
pub(super) const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;

pub(super) const PLACEHOLDER_IMAGE_TEXT: &str = "[Image]";

pub(super) fn detect_image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(ImageFormat::Gif)
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(ImageFormat::Webp)
    } else {
        None
    }
}

pub(super) fn is_image_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif"
            )
        })
}

pub(super) fn build_image_attachment(name: String, format: ImageFormat, bytes: Vec<u8>) -> AttachedFile {
    let data_base64 = BASE64.encode(&bytes);
    let preview = Arc::new(Image::from_bytes(format, bytes));
    AttachedFile {
        name,
        kind: AttachmentKind::Image {
            mime_type: format.mime_type().to_string(),
            data_base64,
            preview,
        },
    }
}

pub(super) fn chat_images_from_records(records: Vec<MessageImage>) -> Vec<ChatImage> {
    records
        .into_iter()
        .filter_map(|rec| {
            let format = ImageFormat::from_mime_type(&rec.mime_type)?;
            let bytes = BASE64.decode(rec.data_base64.as_bytes()).ok()?;
            Some(ChatImage {
                preview: Arc::new(Image::from_bytes(format, bytes)),
            })
        })
        .collect()
}

impl BootsApp {
    pub(super) fn attach_pasted_image(&mut self, image: Image, cx: &mut Context<Self>) {
        if !matches!(
            image.format,
            ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Webp | ImageFormat::Gif
        ) {
            self.show_error("Unsupported image format", cx);
            return;
        }
        let current_images = self
            .attachments
            .iter()
            .filter(|a| matches!(a.kind, AttachmentKind::Image { .. }))
            .count();
        if current_images >= MAX_IMAGES_PER_MESSAGE {
            self.show_error(
                format!("Up to {MAX_IMAGES_PER_MESSAGE} images per message"),
                cx,
            );
            return;
        }
        if image.bytes.len() > MAX_IMAGE_BYTES {
            self.show_error("Image is too large (max 5 MB)", cx);
            return;
        }
        let name = format!("image-{}.{}", current_images + 1, image.format.extension());
        self.attachments
            .push(build_image_attachment(name, image.format, image.bytes));
        self.show_toast("Image attached", cx);
        cx.notify();
    }

    pub(super) fn attach_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let existing_images = self
            .attachments
            .iter()
            .filter(|a| matches!(a.kind, AttachmentKind::Image { .. }))
            .count();
        cx.spawn(async move |this, cx| {
            let mut added = Vec::new();
            let mut image_count = existing_images;
            let mut skipped_notice: Option<&'static str> = None;
            for path in paths.into_iter().take(5) {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file")
                    .to_string();
                let Ok(bytes) = std::fs::read(&path) else {
                    continue;
                };
                if let Some(format) = detect_image_format(&bytes) {
                    if image_count >= MAX_IMAGES_PER_MESSAGE {
                        skipped_notice = Some("Up to 4 images per message");
                        continue;
                    }
                    if bytes.len() > MAX_IMAGE_BYTES {
                        skipped_notice = Some("Image skipped (max 5 MB)");
                        continue;
                    }
                    image_count += 1;
                    added.push(build_image_attachment(name, format, bytes));
                } else if is_image_extension(&path) {
                    skipped_notice = Some("Unsupported or invalid image file");
                } else {
                    let clipped = if bytes.len() > 65_536 {
                        &bytes[..65_536]
                    } else {
                        &bytes
                    };
                    let content = String::from_utf8_lossy(clipped).to_string();
                    added.push(AttachedFile {
                        name,
                        kind: AttachmentKind::Text { content },
                    });
                }
            }
            if !added.is_empty() || skipped_notice.is_some() {
                let count = added.len();
                let added_images = added
                    .iter()
                    .filter(|a| matches!(a.kind, AttachmentKind::Image { .. }))
                    .count();
                let _ = this.update(cx, |app, cx| {
                    app.attachments.extend(added);
                    if count > 0 {
                        let msg = if added_images == count {
                            format!(
                                "Attached {count} image{}",
                                if count == 1 { "" } else { "s" }
                            )
                        } else {
                            format!("Attached {count} file{}", if count == 1 { "" } else { "s" })
                        };
                        app.show_toast(msg, cx);
                    } else if let Some(notice) = skipped_notice {
                        app.show_error(notice, cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn prompt_attach_files(&mut self, cx: &mut Context<Self>) {
        self.composer_plus_open = false;
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach images or files".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.attach_paths(paths, cx);
            });
        })
        .detach();
    }
}
