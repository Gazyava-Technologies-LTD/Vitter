enum ViberSessionPhase {
  idle,
  startingEngine,
  loginQr,
  loginActivating,
  loginError,
  authenticated,
}

class ViberQrState {
  const ViberQrState({
    this.qrCodeUrl = '',
    this.expired = false,
    this.connectedToSn = false,
    this.errorTitle = '',
    this.errorMessage = '',
  });

  final String qrCodeUrl;
  final bool expired;
  final bool connectedToSn;
  final String errorTitle;
  final String errorMessage;
}

class ViberAccount {
  const ViberAccount({
    this.contactId = '',
    this.phone = '',
    this.displayName = '',
    this.avatarPath = '',
    this.connected = false,
    this.engineVersion = 'vitter_core 0.1.0 (protocol 51)',
  });

  final String contactId;
  final String phone;
  final String displayName;
  final String avatarPath;
  final bool connected;
  final String engineVersion;
}

class ViberChat {
  const ViberChat({
    required this.id,
    required this.name,
    this.groupId = 0,
    this.peerNumber = '',
    this.lastMessage = '',
    this.lastMessageSender = '',
    this.lastMessageTime = 0,
    this.timestamp = '',
    this.unreadCount = 0,
    this.avatarDownloadId = '',
    this.avatarPath = '',
    this.isMuted = false,
    this.isPinned = false,
    this.isGroup = false,
    this.memberCount = 0,
    this.chatType = 0,
    this.pinnedMessageToken = 0,
    this.isArchived = false,
  });

  final String id;
  final String name;
  final int groupId;
  final String peerNumber;
  final String lastMessage;
  final String lastMessageSender;
  final int lastMessageTime;
  final String timestamp;
  final int unreadCount;
  final String avatarDownloadId;
  final String avatarPath;
  final bool isMuted;
  final bool isPinned;
  final bool isGroup;
  final int memberCount;

  /// 0 = direct, 1 = group, 2 = community/channel, 3 = business/public account, 4 = my notes
  final int chatType;
  final int pinnedMessageToken;
  final bool isArchived;

  bool get isCommunity => chatType == 2;
  bool get isBusiness => chatType == 3;
  bool get isMyNotes => chatType == 4;
}

class ViberEditHistoryEntry {
  const ViberEditHistoryEntry({
    required this.body,
    this.editedAtMs = 0,
  });

  final String body;
  final int editedAtMs;
}

class ViberMessage {
  const ViberMessage({
    required this.id,
    required this.text,
    this.chatId = '',
    this.senderId = '',
    this.senderName = '',
    this.rawTimestamp = 0,
    this.timestamp = '',
    this.isOutgoing = false,
    this.mediaType = 0,
    this.downloadId = '',
    this.bucket = '',
    this.mediaPath = '',
    this.thumbPath = '',
    this.msgInfo = '',
    this.lat = 0,
    this.lon = 0,
    this.duration = 0,
    this.status = 0,
    this.isEdited = false,
    this.isPinned = false,
    this.reactions = const {},
    this.noteChecked = false,
    this.isDeletedRemotely = false,
    this.editHistory = const [],
  });

  final String id;
  final String chatId;
  final String text;
  final String senderId;
  final String senderName;
  final int rawTimestamp;
  final String timestamp;
  final bool isOutgoing;
  final int mediaType;
  final String downloadId;
  final String bucket;
  final String mediaPath;
  final String thumbPath;
  final String msgInfo;
  final int lat;
  final int lon;
  final int duration;
  final int status;
  final bool isEdited;
  final bool isPinned;
  final Map<String, List<String>> reactions;
  final bool noteChecked;
  final bool isDeletedRemotely;
  final List<ViberEditHistoryEntry> editHistory;

  int get tokenInt => int.tryParse(id) ?? 0;
}

class ViberContact {
  const ViberContact({
    required this.id,
    this.phoneNumber = '',
    this.memberId = '',
    this.name = '',
    this.avatarDownloadId = '',
    this.avatarPath = '',
    this.isBlocked = false,
  });

  final String id;
  final String phoneNumber;
  final String memberId;
  final String name;
  final String avatarDownloadId;
  final String avatarPath;
  final bool isBlocked;
}

class ViberOnlineStatus {
  const ViberOnlineStatus({
    this.isOnline = false,
    this.lastOnlineMs = 0,
  });

  final bool isOnline;
  final int lastOnlineMs;
}

class ViberSyncState {
  const ViberSyncState({
    this.active = false,
    this.progress = 0.0,
    this.stage = '',
  });

  final bool active;
  final double progress;
  final String stage;
}

class ViberMember {
  const ViberMember({
    required this.contactId,
    required this.name,
    this.phone = '',
    this.avatarDownloadId = '',
    this.avatarPath = '',
    this.isAdmin = false,
  });

  final String contactId;
  final String name;
  final String phone;
  final String avatarDownloadId;
  final String avatarPath;
  final bool isAdmin;
}
