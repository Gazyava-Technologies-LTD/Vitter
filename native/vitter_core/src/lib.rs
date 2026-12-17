pub mod codec;
pub mod crypto;
pub mod engine;
pub mod ffi;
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
    /// 5. Sends an encrypted `KeepAlive(6)` and verifies encrypted `KeepAliveReply(7)`!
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

        // Send TWO encrypted KeepAlive (opcode 6) packets in a row and verify BOTH get KeepAliveReply (7)!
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
}
