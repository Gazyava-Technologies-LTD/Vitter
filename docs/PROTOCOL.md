# Протокол Viber Desktop (v29.9.2 / protocol_ver = 51)

Спецификация восстановлена статическим анализом `Viber.exe` 29.9.2 (`x86_64`, PE32+) для реализации полностью автономного кроссплатформенного ядра `vitter_core` (без запуска процесса `Viber.exe`).

---

## 1. Эндпоинты

- **SN (Service Node) TCP:** `aloha46.viber.com:5242`
- **WebAPI (XML POST):** `https://activations-dtp.viber.com/viber/viber.php?function=<Fn>`
  - `SecondaryPreRegister`
  - `ActivateUser`
- **Media / CDN:**
  - Download: `https://share.viber.com/download.php`, `download_photo.php`, `https://share.cdn.viber.com/group_download?type=%1&id=%2&filetype=%3%4`, `https://media.viber.com/share/download`
  - Upload: `https://share.viber.com/upload.php`, `upload_photo.php`, `upload_content.php`, `https://media.viber.com/share/upload`
  - Stickers: `https://content.cdn.viber.com/stickers/%1/%2/%3.%4`, `https://market.viber.com/stickers/static/data/product/stickers.%1.json`

---

## 2. Транспорт, Fake-TLS и SecureChannel

### 2.1. Fake-TLS обертка (`sub_141379280` / `sub_141379560`)
- **TX пакет 1:** TLS ClientHello (`16 03 01`, `len = payload + 87`, handshake `01 00`, `len = payload + 83`, TLS 1.2 `03 03`, `time_u32_be`, 28 random bytes, session_id_len `0x20`, 32 random bytes, ciphers `00 06 00 05 00 04 00 9C`, comp `01 00`, ext_len `payload + 4`, SessionTicket ext `00 23`, `u16_be(payload.len)`, `payload`).
- **TX пакет 2:** ChangeCipherSpec (`14 03 03 00 01 01`) + Handshake (`16 03 03`, `u16_be(payload.len + 1)`, `0x42`, `payload`).
- **TX пакет 3+:** ApplicationData (`17 03 01`, `u16_be(payload.len)`, `payload`).
- **RX:** 5-байтный заголовок TLS-записи `(type: u8, ver: u16, len: u16_be)`:
  - `type == 23` (AppData): `payload` напрямую.
  - `type == 22`, `hs_type == 0x01`: расширение `0x0023`.
  - `type == 22`, `hs_type == 0x04`: пропустить 7 байт, `u16_be(len)` + `payload`.
  - `type == 22`, `hs_type == 0x42`: оставшиеся `len - 1` байт.
  - `type == 20` (ChangeCipherSpec): пропустить.

### 2.2. Заголовок пакета Viber (20 байт, Little-Endian)
| Смещение | Размер | Поле | Описание |
| :--- | :--- | :--- | :--- |
| `0` | 2 | `length` | Полная длина пакета (заголовок + тело) |
| `2` | 4 | `cid` | Client ID (`0` до получения `CLoginReplyMsg`) |
| `6` | 4 | `magic` | `0x8003FFFC` |
| `10` | 2 | `opcode` | Код сообщения (`& 0x7FFF`) |
| `12` | 4 | `seq` | Порядковый номер |
| `16` | 4 | `flags` | Флаги (`0` при логине) |
| `20` | `len-20` | `body` | Тело сообщения |

### 2.3. KDF и транспортный шифр (`sub_1410121D0`, `sub_14115D2C0`, `sub_14133B190`, `sub_14133D8F0`)
- Константный ключ `K_STATIC` (`0x144C63D68`): `94fe84d2c976e12c5b40c8ed8e0d3389126c6f1583ab9044f28602c1e66464e9`
- Pre-registration `user_key`: `[0x55; 32]` (после `ActivateUser` — 32 байта из 64-hex `<DeviceKey>`).
- `root_key = HMAC_SHA256(K_STATIC, udid[20] || user_key[32])`
- `challenge_hmac_key = HMAC_SHA256(root_key, u32_le(46))`
- После получения `CLoginChallengeMsg.challenge[32]`:
  - `master_secret = HMAC_SHA256(root_key, challenge[32])`
  - `reconnect_hmac_key = HMAC_SHA256(master_secret, u32_le(47))`
  - `tx_aes_key = HMAC_SHA256(master_secret, u32_le(42))`
  - `rx_aes_key = HMAC_SHA256(master_secret, u32_le(43))`
  - `tx_hmac_key = HMAC_SHA256(master_secret, u32_le(44))`
  - `rx_hmac_key = HMAC_SHA256(master_secret, u32_le(45))`
  - `tx_counter = 0`, `rx_counter = 0`
- После получения `CLoginReplyMsg` (opcode `2`) включается `CSecureEncoder2` / `CSecureDecoder2`:
  - `pt = pkt[2..]` (18-байтный заголовок без 2-байтной длины + тело).
  - `counter = ++tx_counter`
  - `hdr = u16_le(pt.len + 38) || u32_le(counter)` (6 байт открыто)
  - `mac = HMAC_SHA256(tx_hmac_key, hdr || pt)` (32 байта)
  - `enc_body = AES_256_CTR(key = tx_aes_key, iv_block(i) = [u32_le(counter), u32_le(i+1), 0u64], mac || pt)`
  - Выходной кадр: `hdr || enc_body`, далее оборачивается в Fake-TLS.

---

## 3. Рукопожатие SN и вторичная QR-авторизация

### 3.1. SN Handshake
1. **C -> S `CSecureLoginMsg` (opcode `89`, 84 байта):**
   `cid(u32)`, `udid[20]`, `flags(u8 = 3)`, `reconnect_counter(u32 = 0)`, `reconnect_mac[32]`, `system_type(u16 = 4)`, `client_flags(u64 = 0x2000)`, `protocol_ver(u16 = 51)`, `network_type(u8 = 1)`, `mcc(u16 = 0)`, `timestamp_sec(u64)`.
2. **S -> C `CLoginChallengeMsg` (opcode `90`):**
   `ver_flags(u32)`, `challenge[32]`, опционально `ipv4`, `ipv6`, `port`, `ts1`, `ts2`.
3. **C -> S `CLoginResponseMsg` (opcode `91`):**
   - `prefix_27 = udid[20] || system_type(u16) || app_ver_packed(u16) || protocol_ver(u16) || flags(u8)`
   - `mac[32] = HMAC_SHA256(challenge_hmac_key, prefix_27 || challenge[32])`
   - `network_type(u8)`, `device_info` (7 строк с `\0` + `u8`, `u16`, `u8`), `sys_features(u32 = (51 << 16) | 0x492)`, `client_flags(u64)`, `extra(u32)`, `mcc(u16)`.
4. **S -> C `CLoginReplyMsg` (opcode `2`):**
   Возвращает `CID`, `KeepAliveInterval`, `LoginStatus`, `EncodeType`, `MemberId`, `EncryptedMemberID`, `MediaUrlFormatters` и др.
5. **KeepAlive:** C -> S opcode `6`, S -> C opcode `7`.

### 3.2. Вторичная активация по QR-коду
1. Генерация `udid: [u8; 20]` (40 hex) и X25519 keypair (`priv[0] &= 0xF8`, `priv[31] = (priv[31] & 0x3F) | 0x40`; публичный ключ кодируется кастомным Base64: `+ -> -`, `/ -> _`, `= -> .`).
2. `POST https://activations-dtp.viber.com/viber/viber.php?function=SecondaryPreRegister` (`XMLDOC=...`).
3. Подключение к SN с `user_key = [0x55; 32]` и прохождение рукопожатия (`89 -> 90 -> 91 -> 2`).
4. Отображение QR URI: `viber://auth?u=<40-hex-UDID>&k=<44-char-custom-b64-X25519-pub>&r=1&v=2`.
5. Получение `CSecureActivationCodeReceiveMsg` (opcode `296`): `udid[20]`, `token: u64`, `encrypted_blob: Bytes(u16+raw)`, опционально `plain_code`, `extra`, `country_code`, `phone_number`.
6. Немедленный ACK: opcode `297` с телом `token: u64_le`.
7. Расшифровка `encrypted_blob = [ephem_pub: 32][ciphertext: N][mac: 32]`:
   - `shared = X25519(qr_priv, ephem_pub)`
   - `sym_key = SHA256(shared)`
   - Проверка `mac == HMAC_SHA256(sym_key, ciphertext)`
   - `activation_code = Salsa20(key = sym_key, nonce = b"hTWZKT3E", ciphertext)`
8. `POST https://activations-dtp.viber.com/viber/viber.php?function=RegisterUser` (`LWRegistrationState` -> `<RegisterUserRequest>` с `<PhoneNumber>`, `<PushToken>`, `<CountryIDDCode>`, `<UDID>`, `<DeviceType>Desktop</DeviceType>`, `<SystemVersion>`, `<System>`, `<ViberVersion>`, `<SecondaryDevice>1</SecondaryDevice>`, `<Language>en-US</Language>`, `<SecureMessaging>1</SecureMessaging>`, `<SixDigitsCode>1</SixDigitsCode>`, `<SecondaryPreReg>1</SecondaryPreReg>`) — привязывает `UDID` к номеру телефона (`<Status>1</Status>` = OK).
9. `POST https://activations-dtp.viber.com/viber/viber.php?function=ActivateUser` (`LWActivationState` -> `<ActivateUserRequest>` с `<UDID>`, `<ActivationCode>`, `<ProtocolVersion>51</ProtocolVersion>`, `<Language>en-US</Language>`, `<System>Windows</System>`).
10. Парсинг `<ActivateUserResponse>`: `<Status>` (`1` или `0` = OK), `<DeviceKey>` (64 hex -> `user_key[32]`), `<PhoneNumber>`, `<MID>`.
11. Переподключение к SN с реальным `user_key[32]`.

---

## 4. Универсальная бинарная сериализация `SimpleRTTI` (`sub_141043150`)

Все 338 сообщений `SimpleRTTI` кодируются позиционно без тегов полей (в порядке регистрации; отсутствующие хвостовые опциональные поля заполняются значениями по умолчанию при достижении конца буфера):

- `u8`/`i8`/`bool`: 1 байт; `u16`/`i16`: 2 байта LE; `u32`/`i32`: 4 байта LE; `u64`/`i64`: 8 байт LE.
- `UDID`: 20 байт; `Bytes16`/`Bytes32`/`Bytes64`: 16 / 32 / 64 байта.
- `String`: `len: u16_le`; при `len > 0` — `len` байт с завершающим `\0` (пустая строка: `0x0001, 0x00` или `0x0000`).
- `Bytes`: `len: u16_le` + `len` сырых байт.
- `ArrayU16<T>`: `count: u16_le` + `count` элементов.
- `ArrayU32<T>`: `count: u32_le` + `count` элементов.
- `Extended<T>`: `byte_len: u16_le` + `byte_len` байт (позволяет пропускать неизвестные новые хвостовые поля).
- `ExtArray<T>`: `count: u16_le`, далее для каждого элемента `elem_len: u16_le` + `elem_len` байт.
- `Map<K, V>`: `count: u16_le` + `count` пар `(K, V)`.
- `ExtMap<K, V>`: `count: u16_le` + `count` пар `(K, val_len: u16_le, V)`.

---

## 5. Ключевые опкоды приложений

| Opcode | Сообщение | Назначение |
| :--- | :--- | :--- |
| `2` | `CLoginReplyMsg` | Ответ на SN-логин |
| `6` / `7` | KeepAlive / Reply | Поддержание соединения |
| `42` / `43` | `CUserIsTypingMsg` / `CSendUserIsTypingMsg` | Индикатор набора (1:1) |
| `73` / `74` | `CSendMessageMsg` / `CSendMessageReplyMsg` | Отправка 1:1 сообщения |
| `75` / `76` | `CMessageReceivedMsg` / `CMessageReceivedAckMsg` | Приём 1:1 сообщения + ACK |
| `85` / `86` | `CMessageDeliveredMsg` / `CMessageDeliveredAckMsg` | Статус доставки + ACK |
| `89` / `90` / `91` | `CSecureLoginMsg` / `Challenge` / `Response` | Рукопожатие SN |
| `99` / `101` | `CSendGroupMsg` / `CGroupMessageReceivedMsg` | Отправка / приём группового сообщения |
| `104` / `105` | `CGetGroupInfoMsg` / `CGetGroupInfoReplyMsg` | Информация о группе и участниках |
| `127`..`144`, `163`..`166` | `CSyncMessages*`, `CSyncGroup*`, `CSyncConversation*` | Синхронизация статусов прочтения/удаления |
| `184` / `185` | `CRecoverGroupsMsg` / `CRecoverGroupsReplyMsg` | Восстановление списка групп |
| `296` / `297` | `CSecureActivationCodeReceiveMsg` / Ack | Получение зашифрованного кода активации QR |
| `305` / `306` / `312` | `CEnd2EndRecvStartSession` / `SecureMsg` / `SecureGroupMsg` | E2EE-сессии и шифрованные сообщения |
| `351` | `CEnd2EndInitiateSecondarySyncReplyMsg` | Инициация E2EE-синхронизации истории |
| `410` / `171` | `CAddressBookForSecondaryV2Msg` / Ack | Адресная книга для вторичного устройства |
| `412` / `413` | `CGetUsersDetailsV2Msg` / `CGetUsersDetailsV2ReplyMsg` | Получение имён, номеров и аватаров по MID/номеру |
| `449` / `450` | `CRecoverGroupChatsMsg` / `CRecoverGroupChatsReplyMsg` | Восстановление групповых чатов (v2) |
| `483`..`486` | `CSyncDataToMyDevicesMsg` / `Reply` | Кросс-девайсная синхронизация зашифрованных данных |
| `528` / `529` | `CGetDownloadDetailsMsg` / `CGetDownloadDetailsReplyMsg` | Получение `DownloadID`/`BucketName` для медиа |
| `728` / `729` | `CGetPersonalDetailsMsg` / `CGetPersonalDetailsReplyMsg` | Персональные данные аккаунта |
