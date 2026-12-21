use ironrdp_bulk::{BulkCompressor, CompressionType as BulkCompressionType};
use ironrdp_pdu::rdp::client_info::CompressionType;
use ironrdp_pdu::rdp::headers::ShareDataPdu;
use ironrdp_session::{ActiveStage, ActiveStageBuilder};
use ironrdp_svc::StaticChannelSet;

fn compressed_context(
    data: Vec<u8>,
    flags: ironrdp_pdu::rdp::headers::CompressionFlags,
    pdu_type: ironrdp_pdu::rdp::headers::ShareDataPduType,
    compression_type: CompressionType,
) -> ironrdp_pdu::rdp::headers::ShareDataCtx {
    ironrdp_pdu::rdp::headers::ShareDataCtx {
        initiator_id: 1002,
        channel_id: 1003,
        share_id: 1,
        pdu_source: 1002,
        compression_flags: flags,
        compression_type,
        pdu: ShareDataPdu::Compressed { pdu_type, data },
    }
}

fn compressed_stage(compression_type: CompressionType) -> ActiveStage {
    ActiveStageBuilder {
        static_channels: StaticChannelSet::new(),
        user_channel_id: 1001,
        io_channel_id: 1003,
        message_channel_id: None,
        share_id: 1,
        compression_type: Some(compression_type),
        enable_server_pointer: false,
        pointer_software_rendering: false,
    }
    .build()
}

#[test]
fn reactivation_decodes_xrdp_font_map_with_history_control_flags() {
    use ironrdp_pdu::rdp::headers::{CompressionFlags, ShareDataPduType};

    // oracle: XRDP FontMap captured after a resize; number=0, total=0, FIRST|LAST, entrySize=4.
    let mut stage = compressed_stage(CompressionType::Rdp61);
    let ctx = compressed_context(
        vec![0, 0, 0, 0, 3, 0, 4, 0],
        CompressionFlags::FLUSHED,
        ShareDataPduType::FontMap,
        CompressionType::Rdp61,
    );
    let ctx = stage.decode_reactivation_share_data(ctx).unwrap();
    assert!(matches!(ctx.pdu, ShareDataPdu::FontMap(_)));
    assert!(ctx.compression_flags.is_empty());
    assert_eq!((ctx.initiator_id, ctx.channel_id, ctx.share_id), (1002, 1003, 1));
}

#[test]
fn reactivation_preserves_shared_compression_history() {
    use ironrdp_pdu::rdp::headers::{CompressionFlags, ShareDataPduType};

    // oracle: lossless compression preserves the input across reactivation.
    let source = vec![b'A'; 1024];
    let mut encoder = BulkCompressor::new(BulkCompressionType::Rdp5);
    let mut stage = compressed_stage(CompressionType::K64);
    for _ in 0..2 {
        let (size, flags) = encoder.compress(&source).unwrap();
        assert_ne!(flags & ironrdp_bulk::flags::PACKET_COMPRESSED, 0);
        let ctx = compressed_context(
            encoder.compressed_data(size).to_vec(),
            CompressionFlags::from_bits_retain((flags & !ironrdp_bulk::flags::COMPRESSION_TYPE_MASK) as u8),
            ShareDataPduType::Update,
            CompressionType::K64,
        );
        let ctx = stage.decode_reactivation_share_data(ctx).unwrap();
        assert!(matches!(ctx.pdu, ShareDataPdu::Update(data) if data == source));
        assert!(stage.reactivate(1003, 1001, 1, false, false, 1600));
    }
}

#[test]
fn reactivation_rejects_malformed_compressed_payload() {
    // oracle: a single byte cannot encode the captured eight-byte FontMap.
    use ironrdp_pdu::rdp::headers::{CompressionFlags, ShareDataPduType};

    let mut stage = compressed_stage(CompressionType::Rdp61);
    let ctx = compressed_context(
        vec![0],
        CompressionFlags::FLUSHED,
        ShareDataPduType::FontMap,
        CompressionType::Rdp61,
    );
    assert!(stage.decode_reactivation_share_data(ctx).is_err());
}
