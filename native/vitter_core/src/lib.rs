pub mod codec;
pub mod crypto;
pub mod e2ee;
pub mod engine;
pub mod ffi;
pub mod history_import;
pub mod keystore;
pub mod messages;
pub mod storage;
pub mod transport;
pub mod web_api;

#[cfg(test)]
mod live_tests {
    use crate::crypto::{generate_udid, PREREG_USER_KEY};
    use crate::engine::perform_sn_handshake;
    use crate::messages::{encode_keep_alive, OP_KEEP_ALIVE, OP_KEEP_ALIVE_REPLY};
    use crate::transport::{DEFAULT_SN_HOST, DEFAULT_SN_PORT};
    use crate::web_api::WebApiClient;

    /// Live end-to-end verification against Viber's real production servers:
    /// 1. Calls `SecondaryPreRegister` XML WebAPI
    /// 2. Connects TCP to `aloha46.viber.com:443` with Fake-TLS
    /// 3. Completes full `CSecureLoginMsg(89) -> CLoginChallengeMsg(90) -> CLoginResponseMsg(91) -> CLoginDoneMsg(92) -> CLoginReplyMsg(2)`
    /// 4. Switches to AES-256-CTR + HMAC-SHA256 `CSecureEncoder2`/`Decoder2`
    /// 5. Sends two encrypted `KeepAlive(6)` packets and verifies both encrypted `KeepAliveReply(7)` replies.
    #[tokio::test]
    #[ignore]
    async fn live_viber_sn_handshake_and_encrypted_keepalive() {
        let udid = generate_udid();
        let udid_hex = hex::encode(udid);
        let web = WebApiClient::new().expect("web api client");
        let pre = web
            .secondary_pre_register(&udid_hex)
            .await
            .expect("SecondaryPreRegister HTTP call");
        println!("SecondaryPreRegister -> {:?}", pre);
        assert_eq!(pre.status, 1, "SecondaryPreRegister status should be 1 (OK)");

        let (mut sn, reply) =
            perform_sn_handshake(DEFAULT_SN_HOST, DEFAULT_SN_PORT, &udid, &PREREG_USER_KEY)
                .await
                .expect("SN handshake");
        println!(
            "CLoginReplyMsg -> cid={}, ka={}, status={}, encode_type={}, geo={}",
            reply.cid,
            reply.keep_alive_interval,
            reply.login_status,
            reply.encode_type,
            reply.geo_country_code
        );
        assert!(reply.cid > 0, "expected non-zero CID");

        for round in 1..=2 {
            let seq = sn.alloc_seq();
            sn.send_packet(OP_KEEP_ALIVE, seq, 0, &encode_keep_alive())
                .await
                .expect("send encrypted KeepAlive");
            let mut got_ka = false;
            for _ in 0..8 {
                let (hdr, _body) =
                    tokio::time::timeout(std::time::Duration::from_secs(10), sn.recv_packet())
                        .await
                        .expect("timeout waiting for KeepAliveReply")
                        .expect("decrypt SN packet");
                println!(
                    "Round {round} Encrypted RX -> opcode={}, cid={}, seq={}",
                    hdr.opcode, hdr.cid, hdr.seq
                );
                if hdr.opcode == OP_KEEP_ALIVE_REPLY {
                    got_ka = true;
                    break;
                }
            }
            assert!(got_ka, "expected encrypted KeepAliveReply (opcode 7) on round {round}");
        }
    }

    /// Live diagnostic probe against the existing saved local session (never prints secrets or PII).
    #[tokio::test]
    #[ignore]
    async fn live_probe_sync_history() {
        use std::path::PathBuf;
        use std::time::Duration;
        use crate::crypto::{decode_device_key_hex, decode_udid_hex};
        use crate::e2ee::E2eeState;
        use crate::engine::perform_sn_handshake_with_e2ee;
        use crate::messages::*;
        use crate::storage::Storage;

        let appdata = std::env::var("APPDATA").expect("APPDATA env");
        let data_dir = PathBuf::from(appdata).join("dev.gitveu").join("vitter").join("vitter");
        let storage = Storage::open(&data_dir.join("vitter.db")).expect("open db");
        let acc = storage.load_account().expect("load acc").expect("no saved account");
        let udid = decode_udid_hex(&acc.udid_hex).expect("udid");
        let key = decode_device_key_hex(&acc.device_key_hex).expect("key");
        let e2ee_path = data_dir.join("e2ee_state.json");
        let mut e2ee = E2eeState::load(&e2ee_path);
        let id_pub = e2ee.account_id_pub().expect("no account_id_priv");
        let spk = e2ee.generate_prekeys(1)[0];
        e2ee.save(&e2ee_path);

        let (mut sn, reply) = perform_sn_handshake_with_e2ee(
            DEFAULT_SN_HOST,
            DEFAULT_SN_PORT,
            &udid,
            &key,
            &id_pub,
            &spk,
        )
        .await
        .expect("sn handshake");
        println!(
            "LOGIN: cid={} status={} flags={} ka={} has_dl_url={}",
            reply.cid,
            reply.login_status,
            reply.flags,
            reply.keep_alive_interval,
            !reply.download_url.is_empty()
        );
        assert_eq!(reply.login_status, 0);

        let seq_ka = sn.alloc_seq();
        sn.send_packet(OP_KEEP_ALIVE, seq_ka, 0, &encode_keep_alive()).await.unwrap();

        let udid_hex = hex::encode(udid);
        let mut got_134 = false;
        let mut count_114 = 0usize;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
        while tokio::time::Instant::now() < deadline {
            match tokio::time::timeout(Duration::from_millis(800), sn.recv_packet()).await {
                Ok(Ok((hdr, body))) => {
                    if hdr.opcode == OP_GROUP_CHANGED {
                        count_114 += 1;
                        if let Ok(gc) = GroupChangedHeader::decode(&body) {
                            let s = sn.alloc_seq();
                            let _ = sn
                                .send_packet(
                                    OP_GROUP_CHANGED_ACK,
                                    s,
                                    0,
                                    &encode_group_changed_ack(gc.group_id, gc.message_token, gc.flags as u16),
                                )
                                .await;
                        }
                    } else if hdr.opcode == OP_GET_RECENT_MESSAGES_REPLY {
                        got_134 = true;
                        println!("DRAIN: got 134 (acked 114 count={count_114})");
                        break;
                    } else {
                        println!("DRAIN RX: op={} len={}", hdr.opcode, body.len());
                    }
                }
                _ => break,
            }
        }
        println!("POST-DRAIN: got_134={got_134} count_114={count_114}");

        async fn send_483(
            sn: &mut crate::transport::SnConnection,
            e2ee: &mut E2eeState,
            e2ee_path: &PathBuf,
            udid: &[u8; 20],
            json: &str,
            sync_flags: u64,
            label: &str,
        ) {
            let seq = sn.alloc_seq();
            let (ct, tag, rmap) = e2ee.encrypt_sync_data(json.as_bytes()).expect("encrypt_sync_data");
            e2ee.save(e2ee_path);
            let body = encode_sync_data_to_my_devices_encrypted(udid, &ct, &tag, &rmap, 0, sync_flags, seq, 0);
            let ok = sn.send_packet(OP_SYNC_DATA_TO_MY_DEVICES, seq, 0, &body).await.is_ok();
            println!("TX 483 [{label}]: ok={ok} seq={seq} flags={sync_flags} json_len={} peers={}", json.len(), rmap.len());
        }

        async fn wait_485(
            sn: &mut crate::transport::SnConnection,
            e2ee: &mut E2eeState,
            e2ee_path: &PathBuf,
            udid: &[u8; 20],
            udid_hex: &str,
            secs: u64,
        ) -> Vec<(String, String)> {
            let mut events = Vec::new();
            let until = tokio::time::Instant::now() + Duration::from_secs(secs);
            while tokio::time::Instant::now() < until {
                let rem = until.saturating_duration_since(tokio::time::Instant::now());
                match tokio::time::timeout(rem, sn.recv_packet()).await {
                    Ok(Ok((hdr, body))) => {
                        if hdr.opcode == OP_SYNC_DATA_TO_MY_DEVICES_REPLY_1 {
                            let mut r = crate::codec::Reader::new(&body);
                            let st = r.read_u8_or_default();
                            let sq = r.read_u32_or_default();
                            let tok = r.read_u64_or_default();
                            println!("  RX 484: status={st} seq={sq} token={tok}");
                        } else if hdr.opcode == OP_SYNC_DATA_TO_MY_DEVICES_REPLY_2 {
                            let msg = SyncDataFromMyOtherDeviceMsg::decode(&body).unwrap();
                            let ack_seq = sn.alloc_seq();
                            let _ = sn
                                .send_packet(
                                    OP_SYNC_DATA_TO_MY_DEVICES_REPLY_3,
                                    ack_seq,
                                    0,
                                    &encode_sync_data_from_other_device_ack(udid, msg.token),
                                )
                                .await;
                            let plain = e2ee
                                .decrypt_sync_data(msg.from_cid, &msg.ratchet, &msg.encrypted_data, &msg.data_tag)
                                .ok();
                            e2ee.save(e2ee_path);
                            if let Some(pb) = plain {
                                let v: serde_json::Value = serde_json::from_slice(&pb).unwrap_or_default();
                                let action = v.get("Action").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                let status = v.get("Status").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                let err_s = v.get("ErrorString").and_then(|x| x.as_str()).unwrap_or("");
                                let sec_eq = v.get("SecondaryID").and_then(|x| x.as_str()) == Some(udid_hex);
                                let keys: Vec<_> = v.as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
                                println!(
                                    "  RX 485: from_cid={} op={} flags={} plain_len={} sec_eq={} action={action} status={status} err={err_s} keys={keys:?}",
                                    msg.from_cid, msg.op_code, msg.sync_flags, pb.len(), sec_eq
                                );
                                events.push((action, status));
                            } else {
                                println!("  RX 485: DECRYPT FAILED from_cid={} flags={}", msg.from_cid, msg.sync_flags);
                            }
                        } else if hdr.opcode != OP_GROUP_CHANGED {
                            println!("  RX op={} len={}", hdr.opcode, body.len());
                        }
                    }
                    _ => break,
                }
            }
            events
        }

        // Test A: Verify duplicate Handshake -> Request while a previous Request is pending causes Rejected,
        // then send Canceled to leave the phone clean!
        let hs_json = sync_history_handshake_json(&udid);
        send_483(&mut sn, &mut e2ee, &e2ee_path, &udid, &hs_json, 1, "Handshake-NoCancel").await;
        let ev1 = wait_485(&mut sn, &mut e2ee, &e2ee_path, &udid, &udid_hex, 3).await;
        if ev1.iter().any(|(a, _)| a == "Handshake") {
            let req_json = sync_history_request_json(&udid, None);
            send_483(&mut sn, &mut e2ee, &e2ee_path, &udid, &req_json, 1, "Request-WhilePending").await;
            let ev2 = wait_485(&mut sn, &mut e2ee, &e2ee_path, &udid, &udid_hex, 4).await;
            println!("Duplicate-while-pending result: {ev2:?}");
        }

        // Clean up: send Canceled so phone has NO stale pending sync session!
        let cancel_json = sync_history_canceled_json(&udid);
        send_483(&mut sn, &mut e2ee, &e2ee_path, &udid, &cancel_json, 1, "Cleanup-Canceled").await;
        wait_485(&mut sn, &mut e2ee, &e2ee_path, &udid, &udid_hex, 2).await;
    }

    /// Full end-to-end live test using the real production `VitterEngine`:
    /// connects with saved credentials, performs `Canceled -> Handshake -> Request -> Accepted -> Completed`,
    /// downloads the encrypted history ZIP from `media.cdn.viber.com`, decrypts it with `DownloadEP`,
    /// and imports all messages into `vitter.db` (never logs secrets or PII).
    #[test]
    #[ignore]
    fn live_e2e_vitter_engine_sync() {
        use std::path::PathBuf;
        use std::time::{Duration, Instant};
        use crate::engine::{CoreEvent, VitterEngine};

        let appdata = std::env::var("APPDATA").expect("APPDATA env");
        let data_dir = PathBuf::from(appdata).join("dev.gitveu").join("vitter").join("vitter");
        let engine = VitterEngine::start(data_dir).expect("init VitterEngine");
        let deadline = Instant::now() + Duration::from_secs(45);
        while Instant::now() < deadline {
            while let Some(ev) = engine.poll_event() {
                match &ev {
                    CoreEvent::SyncProgress { stage, percent } => {
                        println!("EVENT SyncProgress: {percent}% - {stage}");
                        if *percent == 100 && stage.starts_with("Imported ") {
                            let chats = engine.list_chats();
                            let named = chats
                                .iter()
                                .filter(|c| {
                                    !c.name.starts_with("Group #")
                                        && !c.name.starts_with("Community #")
                                })
                                .count();
                            let with_preview = chats
                                .iter()
                                .filter(|c| !c.last_message_text.is_empty())
                                .count();
                            println!(
                                "E2E SUCCESS: chats={} named={} with_preview={}",
                                chats.len(),
                                named,
                                with_preview
                            );
                            engine.shutdown();
                            return;
                        }
                    }
                    CoreEvent::StateChanged { state, error, .. } => {
                        println!("EVENT StateChanged: state={state} err={error}");
                    }
                    CoreEvent::Error { message } => {
                        println!("EVENT Error: {message}");
                    }
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        engine.shutdown();
        panic!("E2E sync timed out before reaching 100% Imported");
    }
}
