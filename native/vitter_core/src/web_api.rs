//! Viber Desktop WebAPI client (`activations-dtp.viber.com`) and Media CDN downloader.
//!
//! Verified against `Viber.exe` 29.9.2 (`sub_140590840`, `sub_140591590`, `sub_1405933D0`,
//! `ProductionServerConfig` at `0x144dc3380`).

use quick_xml::events::Event;
use quick_xml::Reader as XmlReader;
use reqwest::Client;
use thiserror::Error;

pub const WEBAPI_BASE: &str = "https://activations-dtp.viber.com/viber/viber.php";
pub const VIBER_DESKTOP_VERSION: &str = "29.9.2";
pub const VIBER_MEDIA_XUAV: &str = "29.9.2.0-bbc3342";
pub const PROTOCOL_VERSION: u16 = 51;

#[derive(Debug, Error)]
pub enum WebApiError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("XML parse error: {0}")]
    Xml(String),
    #[error("Viber API status {status}: {message}")]
    ApiStatus { status: u32, message: String },
}

#[derive(Debug, Clone)]
pub struct PreRegisterResponse {
    pub status: i32,
    pub error_code: i32,
    pub error_message: String,
    pub qr_code_ttl: i32,
    pub max_retries: i32,
}

#[derive(Debug, Clone)]
pub struct RegisterUserResponse {
    pub status: i32,
    pub error_message: String,
    pub phone_number: String,
}

#[derive(Debug, Clone)]
pub struct ActivateUserResponse {
    pub status: u32,
    pub error_message: String,
    pub device_key_hex: String,
    pub phone_number: String,
    pub phone_platform: String,
    pub member_id: String,
}

#[derive(Clone)]
pub struct WebApiClient {
    http: Client,
}

impl WebApiClient {
    pub fn new() -> Result<Self, WebApiError> {
        let http = Client::builder()
            .user_agent("Viber/29.9.2")
            .timeout(std::time::Duration::from_secs(20))
            .build()?;
        Ok(Self { http })
    }

    /// Calls `POST https://activations-dtp.viber.com/viber/viber.php?function=SecondaryPreRegister`.
    /// Exact tag order, PascalCase names, and raw `XMLDOC=` body verified against `sub_140591C00`,
    /// `sub_140339720`, and `sub_140594320`.
    pub async fn secondary_pre_register(&self, udid_hex: &str) -> Result<PreRegisterResponse, WebApiError> {
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <SecondaryPreRegisterRequest>\n\
             <UDID>{udid_hex}</UDID>\n\
             <PushToken></PushToken>\n\
             <DeviceType>Desktop</DeviceType>\n\
             <SystemVersion>{}</SystemVersion>\n\
             <System>{}</System>\n\
             <ViberVersion>{VIBER_DESKTOP_VERSION}</ViberVersion>\n\
             <Language>en-US</Language>\n\
             </SecondaryPreRegisterRequest>\n",
            current_os_version(),
            current_os_name(),
        );
        let url = format!("{WEBAPI_BASE}?function=SecondaryPreRegister");
        let resp_text = self
            .http
            .post(&url)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(format!("XMLDOC={xml}"))
            .send()
            .await?
            .text()
            .await?;

        parse_pre_register_xml(&resp_text)
    }

    /// Calls `POST https://activations-dtp.viber.com/viber/viber.php?function=RegisterUser`.
    /// Must run AFTER `OP_SECURE_ACTIVATION_CODE_RECEIVE(296)` and BEFORE `ActivateUser`
    /// (`LWRegistrationState` -> `sub_14058F340` + `sub_140592380`).
    pub async fn register_user(
        &self,
        udid_hex: &str,
        country_idd_code: &str,
        phone_number: &str,
    ) -> Result<RegisterUserResponse, WebApiError> {
        let cc = country_idd_code.trim().trim_start_matches('+');
        let num = phone_number.trim();
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <RegisterUserRequest>\n\
             <PhoneNumber>{num}</PhoneNumber>\n\
             <PushToken></PushToken>\n\
             <CountryIDDCode>{cc}</CountryIDDCode>\n\
             <UDID>{udid_hex}</UDID>\n\
             <DeviceType>Desktop</DeviceType>\n\
             <SystemVersion>{}</SystemVersion>\n\
             <System>{}</System>\n\
             <ViberVersion>{VIBER_DESKTOP_VERSION}</ViberVersion>\n\
             <SecondaryDevice>1</SecondaryDevice>\n\
             <Language>en-US</Language>\n\
             <SecureMessaging>1</SecureMessaging>\n\
             <SixDigitsCode>1</SixDigitsCode>\n\
             <SecondaryPreReg>1</SecondaryPreReg>\n\
             </RegisterUserRequest>\n",
            current_os_version(),
            current_os_name(),
        );
        let url = format!("{WEBAPI_BASE}?function=RegisterUser");
        let resp_text = self
            .http
            .post(&url)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(format!("XMLDOC={xml}"))
            .send()
            .await?
            .text()
            .await?;

        parse_register_user_xml(&resp_text)
    }

    /// Calls `POST https://activations-dtp.viber.com/viber/viber.php?function=ActivateUser`.
    /// Exact tag order & raw `XMLDOC=` body verified against `sub_140592F50` & `sub_140594320`.
    pub async fn activate_user(
        &self,
        udid_hex: &str,
        activation_code: &str,
    ) -> Result<ActivateUserResponse, WebApiError> {
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <ActivateUserRequest>\n\
             <UDID>{udid_hex}</UDID>\n\
             <ActivationCode>{activation_code}</ActivationCode>\n\
             <ProtocolVersion>{PROTOCOL_VERSION}</ProtocolVersion>\n\
             <Language>en-US</Language>\n\
             <System>{}</System>\n\
             </ActivateUserRequest>\n",
            current_os_name(),
        );
        let url = format!("{WEBAPI_BASE}?function=ActivateUser");
        let resp_text = self
            .http
            .post(&url)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(format!("XMLDOC={xml}"))
            .send()
            .await?
            .text()
            .await?;

        parse_activate_user_xml(&resp_text)
    }

    /// Downloads media (photos, videos, files, voice, contact/group avatars) via Viber's
    /// live-verified `media.cdn.viber.com/media/*` endpoints (`0x1407f1a50` + `0x1407f6ac0`).
    #[allow(clippy::too_many_arguments)]
    pub async fn download_viber_media(
        &self,
        download_id: &str,
        udid_hex: &str,
        phone_number: &str,
        system_type: u16,
        seq: u32,
        media_type: u8,
        bucket: Option<&str>,
        is_photo: bool,
    ) -> Result<Vec<u8>, WebApiError> {
        if download_id.starts_with("http://") || download_id.starts_with("https://") {
            let resp = self.http.get(download_id).send().await?;
            if resp.status().is_success() {
                return Ok(resp.bytes().await?.to_vec());
            }
            return Err(WebApiError::Xml(format!("HTTP {}", resp.status())));
        }

        let trace_seq = seq.max(1) as u64;
        let xuat = format!(
            "{:x}",
            0x8000_0000_0000_0000u64 | (trace_seq << 32) | trace_seq
        );
        let sdcc = infer_numeric_country_code(phone_number);
        let build_cdn = |path: &str, extra: &[(&str, &str)]| -> String {
            let mut params: Vec<(&str, String)> = vec![
                ("dlid", download_id.to_string()),
                ("rqvr", "1".to_string()),
                ("sdcc", sdcc.clone()),
                ("styp", system_type.to_string()),
                ("udid", udid_hex.to_string()),
                ("vcpv", PROTOCOL_VERSION.to_string()),
            ];
            for (k, v) in extra {
                params.push((*k, (*v).to_string()));
            }
            params.sort_by(|a, b| a.0.cmp(b.0));
            let qs = params
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("&");
            format!("https://media.cdn.viber.com/media/{path}?{qs}&xuat={xuat}&xuav={VIBER_MEDIA_XUAV}")
        };

        let mut urls: Vec<String> = Vec::new();
        if !udid_hex.is_empty() {
            if download_id.starts_with("0-03-") {
                urls.push(build_cdn("user_photo", &[("fltp", "jpg")]));
                urls.push(build_cdn("user_photo", &[("fltp", "jpg"), ("vrnt", "720")]));
            } else if download_id.starts_with("0-04-") {
                urls.push(build_cdn("public_group", &[("fltp", "jpg"), ("usag", "icon")]));
                urls.push(build_cdn("group_chat", &[("fltp", "jpg"), ("usag", "icon")]));
                urls.push(build_cdn("user_photo", &[("fltp", "jpg")]));
            } else if download_id.starts_with("0-05-") {
                urls.push(build_cdn("group_chat", &[("fltp", "jpg"), ("usag", "icon")]));
                urls.push(build_cdn("public_group", &[("fltp", "jpg"), ("usag", "icon")]));
                urls.push(build_cdn("user_photo", &[("fltp", "jpg")]));
            } else if download_id.starts_with("0-02-") {
                if media_type == 3 {
                    urls.push(build_cdn("share_file", &[("fltp", "mp4")]));
                    urls.push(build_cdn("share_file", &[("fltp", "jpg")]));
                } else {
                    urls.push(build_cdn("share_file", &[("fltp", "jpg")]));
                    urls.push(build_cdn("share_file", &[("fltp", "jpg"), ("vrnt", "400")]));
                    urls.push(build_cdn("share_file", &[("fltp", "mp4")]));
                }
            } else if download_id.starts_with("0-01-") || media_type == 10 {
                urls.push(build_cdn("generic_file", &[("ispg", "false")]));
                urls.push(build_cdn("generic_file", &[("ispg", "true")]));
            } else if download_id.starts_with("0-06-") || media_type == 2 || media_type == 9 {
                urls.push(build_cdn("audio_file", &[]));
                urls.push(build_cdn("generic_file", &[("ispg", "false")]));
            } else {
                let fltp = if media_type == 3 { "mp4" } else { "jpg" };
                urls.push(build_cdn("share_file", &[("fltp", fltp)]));
                urls.push(build_cdn("user_photo", &[("fltp", "jpg")]));
                urls.push(build_cdn("public_group", &[("fltp", "jpg"), ("usag", "icon")]));
                urls.push(build_cdn("generic_file", &[("ispg", "false")]));
            }
        }
        if let Some(b) = bucket.filter(|s| !s.is_empty()) {
            let ext = if media_type == 3 {
                "mp4"
            } else if is_photo {
                "jpg"
            } else {
                "bin"
            };
            urls.push(format!(
                "https://share.cdn.viber.com/group_download?type={b}&id={download_id}&filetype={ext}"
            ));
        }

        let mut errors = Vec::new();
        for (idx, url) in urls.iter().enumerate() {
            match self.http.get(url).send().await {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(bytes) = resp.bytes().await {
                        if !bytes.is_empty() {
                            return Ok(bytes.to_vec());
                        }
                    }
                }
                Ok(resp) => errors.push(format!("u{idx}:{}", resp.status().as_u16())),
                Err(e) => errors.push(format!("u{idx}:{e}")),
            }
        }
        Err(WebApiError::Xml(format!(
            "media download failed ({})",
            errors.join(",")
        )))
    }

    /// Downloads media or avatar bytes by `download_id` from Viber's CDN.
    pub async fn download_media(
        &self,
        download_id: &str,
        bucket: Option<&str>,
        is_photo: bool,
    ) -> Result<Vec<u8>, WebApiError> {
        let url = if let Some(b) = bucket.filter(|s| !s.is_empty()) {
            format!("https://share.cdn.viber.com/group_download?type={b}&id={download_id}&filetype=jpg")
        } else if is_photo {
            format!("https://share.viber.com/download_photo.php?dlid={download_id}")
        } else {
            format!("https://share.viber.com/download.php?dlid={download_id}")
        };
        let bytes = self.http.get(&url).send().await?.error_for_status()?.bytes().await?;
        Ok(bytes.to_vec())
    }

    /// Downloads an encrypted SyncHistory archive (`Viber-History-*.zip`) by `download_id`.
    ///
    /// Exact URL format verified against `Viber.exe` 29.9.2 (`0x1407f1ebb`, `0x1407f6ac0`):
    /// `https://media.cdn.viber.com/media/generic_file?dlid=<id>&ispg=false&rqvr=1&sdcc=<idd>&styp=<sys>&udid=<udid>&vcpv=51&xuat=<hex>&xuav=29.9.2.0-bbc3342`
    pub async fn download_history_archive(
        &self,
        download_id: &str,
        udid_hex: &str,
        phone_number: &str,
        system_type: u16,
        seq: u32,
        download_url_template: Option<&str>,
        bucket: Option<&str>,
    ) -> Result<Vec<u8>, WebApiError> {
        let mut urls = Vec::new();
        if download_id.starts_with("http://") || download_id.starts_with("https://") {
            urls.push(download_id.to_string());
        } else {
            let trace_seq = seq.max(1) as u64;
            let xuat = format!("{:x}", 0x8000_0000_0000_0000u64 | (trace_seq << 32) | trace_seq);
            let sdcc = infer_numeric_country_code(phone_number);
            if !udid_hex.is_empty() {
                urls.push(format!(
                    "https://media.cdn.viber.com/media/generic_file?dlid={download_id}&ispg=false&rqvr=1&sdcc={sdcc}&styp={system_type}&udid={udid_hex}&vcpv={PROTOCOL_VERSION}&xuat={xuat}&xuav={VIBER_MEDIA_XUAV}"
                ));
            }
            if let Some(tpl) = download_url_template.filter(|s| !s.is_empty()) {
                if tpl.contains("%s") {
                    urls.push(tpl.replace("%s", download_id));
                } else if tpl.contains("%1") {
                    urls.push(tpl.replace("%1", download_id));
                } else if tpl.contains('?') {
                    urls.push(format!("{tpl}&dlid={download_id}"));
                } else {
                    urls.push(format!("{tpl}?dlid={download_id}"));
                }
            }
            if let Some(b) = bucket.filter(|s| !s.is_empty()) {
                urls.push(format!(
                    "https://share.cdn.viber.com/group_download?type={b}&id={download_id}&filetype=zip"
                ));
            }
            urls.push(format!("https://share.viber.com/download.php?dlid={download_id}"));
            urls.push(format!("https://media.viber.com/share/download?dlid={download_id}"));
        }
        let mut errors = Vec::new();
        for (idx, url) in urls.iter().enumerate() {
            // Retry first CDN URL briefly in case edge propagation takes ~1-2s right after Completed.
            let attempts = if idx == 0 { 3 } else { 1 };
            for attempt in 0..attempts {
                if attempt > 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                }
                match self.http.get(url).send().await {
                    Ok(resp) => {
                        let status = resp.status();
                        if status.is_success() {
                            match resp.bytes().await {
                                Ok(bytes) if !bytes.is_empty() => return Ok(bytes.to_vec()),
                                Ok(_) => errors.push(format!("url#{idx}: empty body")),
                                Err(e) => errors.push(format!("url#{idx}: read err {e}")),
                            }
                        } else {
                            let body_snip = resp.text().await.unwrap_or_default();
                            let short: String = body_snip.chars().take(120).collect();
                            errors.push(format!("url#{idx}: HTTP {status} ({short})"));
                        }
                    }
                    Err(e) => errors.push(format!("url#{idx}: req err {e}")),
                }
            }
        }
        Err(WebApiError::Xml(errors.join(" | ")))
    }

    /// Uploads media bytes using the exact 2-step Viber CloudStorage protocol verified in `Viber.exe` 29.9.2:
    /// 1. `ALLOC https://media.api.viber.com/api/v2/media/{share_file|generic_file|audio_file}?cksm=...&flsz=...`
    ///    returning `{ "Media": { "ObjectID": "<16-hex>", "Upload": { "Method": "PUT", "Url": "...", "Signed": {...} } } }`
    /// 2. `PUT <Upload.Url>` with all `Signed` + `Signed.Custom` headers and the file bytes.
    ///
    /// Returns `(object_id_u64, bucket_name)` on success.
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_viber_media(
        &self,
        payload: &[u8],
        udid_hex: &str,
        phone_number: &str,
        system_type: u16,
        seq: u32,
        media_type: u8,
        ext: &str,
    ) -> Result<(u64, String), WebApiError> {
        use base64::Engine as _;

        let trace_seq = seq.max(1) as u64;
        let xuat = format!(
            "{:x}",
            0x8000_0000_0000_0000u64 | (trace_seq << 32) | trace_seq
        );
        let sdcc = infer_numeric_country_code(phone_number);
        let ext_lower = ext.to_ascii_lowercase();
        let norm_ext = match ext_lower.as_str() {
            "jpeg" => "jpg",
            other => other,
        };
        let (path, fltp, bucket) = match media_type {
            1 | 6 => (
                "share_file",
                if norm_ext.is_empty() { "jpg" } else { norm_ext },
                "media-share",
            ),
            3 | 14 => (
                "share_file",
                if norm_ext.is_empty() { "mp4" } else { norm_ext },
                "media-share",
            ),
            2 => (
                "audio_file",
                if norm_ext.is_empty() { "m4a" } else { norm_ext },
                "",
            ),
            _ => (
                "generic_file",
                if norm_ext.is_empty() { "bin" } else { norm_ext },
                "",
            ),
        };

        let md5_digest = md5_rfc1321(payload);
        let cksm = base64::engine::general_purpose::STANDARD.encode(md5_digest);
        let flsz = payload.len().to_string();

        let mut params: Vec<(&str, String)> = vec![
            ("cksm", percent_encode_query(&cksm)),
            ("flsz", flsz),
            ("fltp", fltp.to_string()),
            ("rqvr", "1".to_string()),
            ("sdcc", sdcc),
            ("styp", system_type.to_string()),
            ("udid", udid_hex.to_string()),
            ("vcpv", PROTOCOL_VERSION.to_string()),
        ];
        if path == "generic_file" {
            params.push(("ispg", "false".to_string()));
        }
        params.sort_by(|a, b| a.0.cmp(b.0));
        let qs = params
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&");

        let alloc_url = format!(
            "https://media.api.viber.com/api/v2/media/{path}?{qs}&xuat={xuat}&xuav={VIBER_MEDIA_XUAV}"
        );
        let alloc_method = reqwest::Method::from_bytes(b"ALLOC")
            .map_err(|e| WebApiError::Xml(format!("bad method: {e}")))?;

        let alloc_resp = self.http.request(alloc_method, &alloc_url).send().await?;
        let alloc_status = alloc_resp.status();
        let alloc_text = alloc_resp.text().await.unwrap_or_default();
        if !alloc_status.is_success() {
            return Err(WebApiError::Xml(format!(
                "ALLOC failed: HTTP {} ({})",
                alloc_status.as_u16(),
                alloc_text.chars().take(120).collect::<String>()
            )));
        }

        let v: serde_json::Value = serde_json::from_str(&alloc_text)
            .map_err(|e| WebApiError::Xml(format!("ALLOC json parse: {e}")))?;
        let media_obj = v
            .get("Media")
            .ok_or_else(|| WebApiError::Xml("ALLOC missing Media".into()))?;
        let obj_hex = media_obj
            .get("ObjectID")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| WebApiError::Xml("ALLOC missing ObjectID".into()))?;
        let object_id = u64::from_str_radix(obj_hex, 16)
            .or_else(|_| obj_hex.parse::<u64>())
            .map_err(|e| WebApiError::Xml(format!("bad ObjectID '{obj_hex}': {e}")))?;

        let upload_obj = media_obj
            .get("Upload")
            .ok_or_else(|| WebApiError::Xml("ALLOC missing Upload".into()))?;
        let upload_url = upload_obj
            .get("Url")
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| WebApiError::Xml("ALLOC missing Upload.Url".into()))?;
        let upload_method_str = upload_obj
            .get("Method")
            .and_then(|x| x.as_str())
            .unwrap_or("PUT");
        let upload_method = reqwest::Method::from_bytes(upload_method_str.as_bytes())
            .unwrap_or(reqwest::Method::PUT);

        let mut req_builder = self.http.request(upload_method, upload_url);
        if let Some(signed) = upload_obj.get("Signed").and_then(|x| x.as_object()) {
            for (k, val) in signed {
                if let Some(s) = val.as_str() {
                    req_builder = req_builder.header(k.as_str(), s);
                } else if let Some(custom) = val.as_object() {
                    for (ck, cv) in custom {
                        if let Some(cs) = cv.as_str() {
                            req_builder = req_builder.header(ck.as_str(), cs);
                        }
                    }
                }
            }
        }

        let put_resp = req_builder.body(payload.to_vec()).send().await?;
        if !put_resp.status().is_success() {
            return Err(WebApiError::Xml(format!(
                "media PUT failed: HTTP {}",
                put_resp.status().as_u16()
            )));
        }

        Ok((object_id, bucket.to_string()))
    }

    /// Fetches OpenGraph / `<title>` metadata for link previews (`MsgInfo`).
    pub async fn fetch_link_preview(&self, url: &str) -> Option<(String, String, String)> {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return None;
        }
        let resp = self
            .http
            .get(url)
            .timeout(std::time::Duration::from_secs(4))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body = resp.text().await.ok()?;
        let head: String = body.chars().take(32_768).collect();
        let title = extract_meta_content(&head, "og:title")
            .or_else(|| extract_html_tag(&head, "title"))
            .unwrap_or_default();
        let desc = extract_meta_content(&head, "og:description")
            .or_else(|| extract_meta_content(&head, "description"))
            .unwrap_or_default();
        let image = extract_meta_content(&head, "og:image").unwrap_or_default();
        if title.is_empty() && desc.is_empty() {
            None
        } else {
            Some((title, desc, image))
        }
    }

    /// Downloads Viber's official business/service catalog (`content.cdn.viber.com/apps/apps.json`)
    /// mapping `External:<viber_id>` service IDs to human brand names (e.g. `13433 -> "GREEN"`, `4733 -> "ГИППО"`).
    pub async fn fetch_viber_apps_catalog(
        &self,
    ) -> Result<std::collections::HashMap<u32, String>, WebApiError> {
        let resp = self
            .http
            .get("https://content.cdn.viber.com/apps/apps.json")
            .header("User-Agent", "Viber")
            .timeout(std::time::Duration::from_secs(20))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(WebApiError::Xml(format!(
                "apps.json HTTP {}",
                resp.status().as_u16()
            )));
        }
        let raw = resp.text().await?;
        let trimmed = raw.trim_start_matches('\u{feff}');
        let val: serde_json::Value = serde_json::from_str(trimmed)
            .map_err(|e| WebApiError::Xml(format!("apps.json parse: {e}")))?;
        let mut map = std::collections::HashMap::new();
        if let Some(arr) = val.get("third_parties_info").and_then(|v| v.as_array()) {
            for entry in arr {
                let id_opt = entry
                    .get("viber_id")
                    .and_then(|v| v.as_u64())
                    .or_else(|| {
                        entry
                            .get("viber_id")
                            .and_then(|v| v.as_str())
                            .and_then(|s| s.parse::<u64>().ok())
                    });
                let name = entry
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if let (Some(id), false) = (id_opt, name.is_empty()) {
                    if id <= u32::MAX as u64 {
                        map.insert(id as u32, name.to_string());
                    }
                }
            }
        }
        Ok(map)
    }

    /// Downloads the official brand icon for a Viber `External:<app_id>` business chat.
    pub async fn download_business_app_icon(&self, app_id: u32) -> Result<Vec<u8>, WebApiError> {
        let url = format!("https://content.cdn.viber.com/apps/icons/360x280/{app_id}/icon.png");
        let resp = self
            .http
            .get(&url)
            .header("User-Agent", "Viber")
            .timeout(std::time::Duration::from_secs(12))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(WebApiError::Xml(format!(
                "business icon HTTP {}",
                resp.status().as_u16()
            )));
        }
        let bytes = resp.bytes().await?;
        if bytes.is_empty() {
            return Err(WebApiError::Xml("empty business icon".into()));
        }
        Ok(bytes.to_vec())
    }
}

fn extract_html_tag(html: &str, tag: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let open = format!("<{tag}");
    let start = lower.find(&open)?;
    let gt = lower[start..].find('>')? + start + 1;
    let close = format!("</{tag}>");
    let end = lower[gt..].find(&close)? + gt;
    let text = html[gt..end].trim().replace('\n', " ").replace('\r', "");
    if text.is_empty() {
        None
    } else {
        Some(text.chars().take(200).collect())
    }
}

fn extract_meta_content(html: &str, name_or_prop: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let needle = name_or_prop.to_ascii_lowercase();
    let mut pos = 0usize;
    while let Some(m) = lower[pos..].find("<meta") {
        let start = pos + m;
        let end = lower[start..].find('>')? + start + 1;
        let tag_l = &lower[start..end];
        if tag_l.contains(&needle) {
            let tag_orig = &html[start..end];
            if let Some(cidx) = tag_l.find("content=") {
                let after = &tag_orig[cidx + 8..];
                let quote = after.chars().next()?;
                if quote == '"' || quote == '\'' {
                    let rest = &after[1..];
                    if let Some(qend) = rest.find(quote) {
                        let val = rest[..qend].trim();
                        if !val.is_empty() {
                            return Some(val.chars().take(300).collect());
                        }
                    }
                }
            }
        }
        pos = end;
    }
    None
}

/// Extracts numeric IDD country code for Viber's `sdcc` query param (`0x1404a6750`).
pub fn infer_numeric_country_code(phone: &str) -> String {
    let digits: String = phone.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.starts_with('1') || digits.starts_with('7') {
        return digits[..1].to_string();
    }
    for prefix3 in ["375", "380", "995", "994", "998", "996", "992", "993", "374", "373", "372", "371", "370", "972", "971"] {
        if digits.starts_with(prefix3) {
            return prefix3.to_string();
        }
    }
    if digits.len() >= 2 {
        digits[..2].to_string()
    } else {
        "1".to_string()
    }
}

pub fn current_os_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "MacOS"
    } else if cfg!(target_os = "linux") {
        "Linux"
    } else {
        "Windows"
    }
}

pub fn current_os_version() -> &'static str {
    if cfg!(target_os = "macos") {
        "14.0"
    } else if cfg!(target_os = "linux") {
        "6.0"
    } else {
        "NT10.0"
    }
}

pub fn parse_pre_register_xml(xml: &str) -> Result<PreRegisterResponse, WebApiError> {
    let mut reader = XmlReader::from_str(xml);
    let mut cur_tag = String::new();
    let mut out = PreRegisterResponse {
        status: -1,
        error_code: 0,
        error_message: String::new(),
        qr_code_ttl: 1000,
        max_retries: 0,
    };
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                cur_tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
            }
            Ok(Event::Text(e)) => {
                let text = e.unescape().map_err(|err| WebApiError::Xml(err.to_string()))?;
                let val = text.trim();
                match cur_tag.as_str() {
                    "Status" => out.status = val.parse().unwrap_or(-1),
                    "ErrorCode" => out.error_code = val.parse().unwrap_or(0),
                    "ErrorMessage" => out.error_message = val.to_string(),
                    "QRCodeTTL" => out.qr_code_ttl = val.parse().unwrap_or(1000),
                    "MaxRetries" => out.max_retries = val.parse().unwrap_or(0),
                    _ => {}
                }
            }
            Ok(Event::End(_)) => cur_tag.clear(),
            Ok(Event::Eof) => break,
            Err(err) => return Err(WebApiError::Xml(err.to_string())),
            _ => {}
        }
    }
    Ok(out)
}

pub fn parse_register_user_xml(xml: &str) -> Result<RegisterUserResponse, WebApiError> {
    let mut reader = XmlReader::from_str(xml);
    let mut cur_tag = String::new();
    let mut out = RegisterUserResponse {
        status: -1,
        error_message: String::new(),
        phone_number: String::new(),
    };
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                cur_tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
            }
            Ok(Event::Text(e)) => {
                let text = e.unescape().map_err(|err| WebApiError::Xml(err.to_string()))?;
                let val = text.trim();
                match cur_tag.as_str() {
                    "Status" => out.status = val.parse().unwrap_or(-1),
                    "ErrorMessage" | "Message" => out.error_message = val.to_string(),
                    "PhoneNumber" => out.phone_number = val.to_string(),
                    _ => {}
                }
            }
            Ok(Event::End(_)) => cur_tag.clear(),
            Ok(Event::Eof) => break,
            Err(err) => return Err(WebApiError::Xml(err.to_string())),
            _ => {}
        }
    }
    Ok(out)
}

pub fn parse_activate_user_xml(xml: &str) -> Result<ActivateUserResponse, WebApiError> {
    let mut reader = XmlReader::from_str(xml);
    let mut cur_tag = String::new();
    let mut out = ActivateUserResponse {
        status: u32::MAX,
        error_message: String::new(),
        device_key_hex: String::new(),
        phone_number: String::new(),
        phone_platform: String::new(),
        member_id: String::new(),
    };
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                cur_tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
            }
            Ok(Event::Text(e)) => {
                let text = e.unescape().map_err(|err| WebApiError::Xml(err.to_string()))?;
                let val = text.trim();
                match cur_tag.as_str() {
                    "Status" => out.status = val.parse().unwrap_or(u32::MAX),
                    "ErrorMessage" | "Message" => out.error_message = val.to_string(),
                    "DeviceKey" => out.device_key_hex = val.to_string(),
                    "PhoneNumber" => out.phone_number = val.to_string(),
                    "PhonePlatform" => out.phone_platform = val.to_string(),
                    "MID" => out.member_id = val.to_string(),
                    _ => {}
                }
            }
            Ok(Event::End(_)) => cur_tag.clear(),
            Ok(Event::Eof) => break,
            Err(err) => return Err(WebApiError::Xml(err.to_string())),
            _ => {}
        }
    }
    Ok(out)
}

fn percent_encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// Pure-Rust RFC 1321 MD5 digest (used for Viber CloudStorage `cksm` query param).
pub fn md5_rfc1321(input: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5,  9, 14, 20, 5,  9, 14, 20, 5,  9, 14, 20, 5,  9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee,
        0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be,
        0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa,
        0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c,
        0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05,
        0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039,
        0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1,
        0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    let mut msg = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let tmp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = tmp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_rfc1321_vectors() {
        assert_eq!(hex::encode(md5_rfc1321(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex::encode(md5_rfc1321(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            hex::encode(md5_rfc1321(b"message digest")),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
    }

    #[test]
    fn parse_register_user_response() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <RegisterUserResponse>
            <Status>1</Status>
            <PhoneNumber>375291234567</PhoneNumber>
        </RegisterUserResponse>"#;
        let parsed = parse_register_user_xml(xml).unwrap();
        assert_eq!(parsed.status, 1);
        assert_eq!(parsed.phone_number, "375291234567");
    }

    #[test]
    fn parse_activate_user_response() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <ActivateUserResponse>
            <Status>0</Status>
            <DeviceKey>0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef</DeviceKey>
            <PhoneNumber>375291234567</PhoneNumber>
            <PhonePlatform>Android</PhonePlatform>
            <MID>mid_abc123</MID>
        </ActivateUserResponse>"#;
        let parsed = parse_activate_user_xml(xml).unwrap();
        assert_eq!(parsed.status, 0);
        assert_eq!(parsed.device_key_hex.len(), 64);
        assert_eq!(parsed.phone_number, "375291234567");
        assert_eq!(parsed.member_id, "mid_abc123");
    }
}
