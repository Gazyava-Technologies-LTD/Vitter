enum ViberSessionPhase {
  idle,
  engineMissing,
  downloadingEngine,
  startingEngine,
  loginWelcome,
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
    this.avatarPath = '',
    this.balanceString = '',
    this.connected = false,
    this.engineVersion = '',
  });

  final String contactId;
  final String phone;
  final String avatarPath;
  final String balanceString;
  final bool connected;
  final String engineVersion;
}

class ViberChat {
  const ViberChat({
    required this.id,
    required this.name,
    this.lastMessage = '',
    this.timestamp = '',
    this.unreadCount = 0,
    this.avatarPath = '',
    this.isMuted = false,
    this.isGroup = false,
    this.isChannel = false,
    this.isCommunity = false,
    this.isBot = false,
    this.isVerified = false,
    this.isReadOnly = false,
  });

  final String id;
  final String name;
  final String lastMessage;
  final String timestamp;
  final int unreadCount;
  final String avatarPath;
  final bool isMuted;
  final bool isGroup;
  final bool isChannel;
  final bool isCommunity;
  final bool isBot;
  final bool isVerified;
  final bool isReadOnly;
}

class ViberMessage {
  const ViberMessage({
    required this.id,
    required this.text,
    this.senderName = '',
    this.timestamp = '',
    this.isOutgoing = false,
    this.mediaPath = '',
    this.type = 'text',
  });

  final String id;
  final String text;
  final String senderName;
  final String timestamp;
  final bool isOutgoing;
  final String mediaPath;
  final String type;
}

class ViberCallState {
  const ViberCallState({
    this.isActive = false,
    this.isEstablished = false,
    this.isInProgress = false,
    this.isVideo = false,
    this.isMuted = false,
    this.chatId = '',
    this.contactId = '',
    this.sharingPaused = false,
  });

  final bool isActive;
  final bool isEstablished;
  final bool isInProgress;
  final bool isVideo;
  final bool isMuted;
  final String chatId;
  final String contactId;
  final bool sharingPaused;
}

class ViberSettingsData {
  const ViberSettingsData({
    this.autoDownloadMedia = true,
    this.autoPlayVideos = true,
    this.activeAudioInput = '',
    this.activeAudioOutput = '',
    this.audioInputCount = 0,
    this.videoInputCount = 0,
  });

  final bool autoDownloadMedia;
  final bool autoPlayVideos;
  final String activeAudioInput;
  final String activeAudioOutput;
  final int audioInputCount;
  final int videoInputCount;
}

class ViberSyncState {
  const ViberSyncState({
    this.available = false,
    this.active = false,
    this.progress = 0.0,
  });

  final bool available;
  final bool active;
  final double progress;
}

class ViberMember {
  const ViberMember({
    required this.contactId,
    required this.name,
    this.phone = '',
    this.avatarPath = '',
    this.isAdmin = false,
  });

  final String contactId;
  final String name;
  final String phone;
  final String avatarPath;
  final bool isAdmin;
}
