//! Script tiêm vào WebView của từng profile: giám sát tin nhắn & chặn tín hiệu đã đọc/đang gõ.

use crate::PrivacyConfig;

pub fn build_injection_script(
    platform: &str,
    profile_id: &str,
    ipc_nonce: &str,
    notify_enabled: bool,
    privacy: &PrivacyConfig,
) -> String {
    let notify_script = build_message_monitor_script(platform, profile_id, ipc_nonce, notify_enabled);
    let privacy_script = build_privacy_script(platform, privacy.block_read_receipts, privacy.block_typing);
    format!("{notify_script}\n{privacy_script}")
}

fn build_message_monitor_script(
    platform: &str,
    profile_id: &str,
    ipc_nonce: &str,
    notify_enabled: bool,
) -> String {
    let plat_js = serde_json::to_string(platform).unwrap_or_else(|_| "\"\"".into());
    let pid_js = serde_json::to_string(profile_id).unwrap_or_else(|_| "\"\"".into());
    let nonce_js = serde_json::to_string(ipc_nonce).unwrap_or_else(|_| "\"\"".into());
    let tpl = r##"
        (function() {
            if (window.top !== window) return;
            if (window.__BCH_NOTIFY_MONITOR_INIT__) {
                if (typeof window.__BCH_SET_NOTIFY_ENABLED__ === 'function') {
                    window.__BCH_SET_NOTIFY_ENABLED__(__NOTIFY_ENABLED__);
                }
                return;
            }
            window.__BCH_NOTIFY_MONITOR_INIT__ = true;

            const PROF_ID = __PROFILE_ID__;
            const PLAT_ID = __PLATFORM_ID__;
            const IPC_NONCE = __IPC_NONCE__;
            const origStringify = JSON.stringify;

            window.__BCH_NOTIFY_ENABLED__ = __NOTIFY_ENABLED__;
            let lastUserClickAt = 0;
            let lastUnreadCount = -1;
            let lastNotifySentAt = 0;
            let seqCounter = 0;
            let pollTick = 0;
            const lastChatUnread = {};
            let chatDigestInit = false;

            const bchTitleQueue = [];
            let bchTitleBusy = false;
            window.__BCH_REAL_TITLE__ = String(document.title || "").indexOf("__BCH_") === 0 ? "" : String(document.title || "");

            function pumpBchTitleQueue() {
                if (bchTitleBusy) return;
                if (bchTitleQueue.length === 0) {
                    const cur = String(document.title || "");
                    if (cur.indexOf("__BCH_") === 0 && window.__BCH_REAL_TITLE__) {
                        document.title = window.__BCH_REAL_TITLE__;
                    }
                    return;
                }
                bchTitleBusy = true;
                try {
                    const cur = String(document.title || "");
                    if (cur && cur.indexOf("__BCH_") !== 0) {
                        window.__BCH_REAL_TITLE__ = cur;
                    }
                    const nextItem = bchTitleQueue.shift();
                    if (nextItem) {
                        document.title = nextItem;
                    }
                } catch (e) {}
                setTimeout(function() {
                    bchTitleBusy = false;
                    if (bchTitleQueue.length > 0) {
                        pumpBchTitleQueue();
                    } else {
                        try {
                            const cur = String(document.title || "");
                            if (cur.indexOf("__BCH_") === 0) {
                                document.title = window.__BCH_REAL_TITLE__ || "";
                            }
                        } catch (e) {}
                    }
                }, 34);
            }

            window.__BCH_TITLE_IPC__ = function(rawTitleMsg, urgent) {
                try {
                    if (!rawTitleMsg || rawTitleMsg.length > 3950) return false;
                    if (!urgent && bchTitleQueue.length > 80) {
                        bchTitleQueue.splice(0, 20);
                    }
                    if (urgent) {
                        bchTitleQueue.unshift(rawTitleMsg);
                    } else {
                        bchTitleQueue.push(rawTitleMsg);
                    }
                    pumpBchTitleQueue();
                    return true;
                } catch (e) {
                    return false;
                }
            };

            window.addEventListener('mousedown', function() { lastUserClickAt = Date.now(); }, { passive: true, capture: true });
            window.addEventListener('keydown', function() { lastUserClickAt = Date.now(); }, { passive: true, capture: true });

            function sendSwitchProfile(targetId) {
                if (!targetId) return;
                window.__BCH_TITLE_IPC__("__BCH_SWITCH_PROFILE__:" + IPC_NONCE + ":" + targetId, true);
            }
            window.__BCH_JUMP_TO_PROFILE__ = sendSwitchProfile;

            window.__BCH_SET_NOTIFY_ENABLED__ = function(enabled) {
                window.__BCH_NOTIFY_ENABLED__ = !!enabled;
                if (!window.__BCH_NOTIFY_ENABLED__) {
                    try {
                        const audios = document.querySelectorAll('audio');
                        for (let i = 0; i < audios.length; i++) {
                            if (!audios[i].controls) {
                                audios[i].pause();
                            }
                        }
                    } catch (e) {}
                }
            };

            function emitProfileEvent(kind, extra) {
                try {
                    const data = extra || {};
                    const payload = {
                        profile_id: PROF_ID,
                        platform: PLAT_ID,
                        kind: kind || "message",
                        unread_count: typeof data.unread_count === 'number' ? data.unread_count : (lastUnreadCount > 0 ? lastUnreadCount : 0),
                        title: String(data.title || "").slice(0, 180),
                        body: String(data.body || "").slice(0, 320),
                    };
                    const jsonStr = origStringify(payload);
                    if (jsonStr.length < 3400) {
                        seqCounter = (seqCounter + 1) % 900000;
                        window.__BCH_TITLE_IPC__("__BCH_EVENT__:" + IPC_NONCE + ":" + seqCounter + ":" + jsonStr, false);
                    }
                } catch (e) {}
            }

            function looksLikeCallText(str) {
                return /(cuộc gọi|cuoc goi nho|đang gọi|gọi đến|gọi video|gọi thoại|incoming call|incoming audio|incoming video|is calling|calling you|missed call|call ended|video call|audio call|voice call|wants to call|muốn gọi)/i.test(str);
            }

            try {
                if (navigator.permissions && typeof navigator.permissions.query === 'function' && !navigator.permissions.query.__bch_wrapped__) {
                    const origPermQuery = navigator.permissions.query.bind(navigator.permissions);
                    const wrappedPermQuery = function(desc) {
                        if (desc && desc.name === 'notifications') {
                            return Promise.resolve({ state: 'granted', onchange: null });
                        }
                        return origPermQuery(desc);
                    };
                    wrappedPermQuery.__bch_wrapped__ = true;
                    navigator.permissions.query = wrappedPermQuery;
                }
            } catch (e) {}

            try {
                if (typeof window.Notification === 'function' && !window.Notification.__bch_wrapped__) {
                    const OrigNotification = window.Notification;
                    const WrappedNotification = function(title, options) {
                        const t = String(title || "");
                        const b = options && options.body ? String(options.body) : "";
                        if (window.__BCH_NOTIFY_ENABLED__ && !looksLikeCallText(t + " " + b)) {
                            lastNotifySentAt = Date.now();
                            emitProfileEvent("message", { title: t, body: b });
                        }
                        return Object.assign(new EventTarget(), { title: t, body: b, close() {} });
                    };
                    WrappedNotification.permission = 'granted';
                    WrappedNotification.requestPermission = function(cb) {
                        if (typeof cb === 'function') {
                            try { cb('granted'); } catch (e) {}
                        }
                        return Promise.resolve('granted');
                    };
                    WrappedNotification.prototype = OrigNotification.prototype;
                    WrappedNotification.__bch_wrapped__ = true;
                    window.Notification = WrappedNotification;
                }
            } catch (e) {}

            try {
                if (typeof ServiceWorkerRegistration !== 'undefined' && ServiceWorkerRegistration.prototype && typeof ServiceWorkerRegistration.prototype.showNotification === 'function') {
                    const origShowNotif = ServiceWorkerRegistration.prototype.showNotification;
                    if (!origShowNotif.__bch_wrapped__) {
                        const wrappedShow = function(title, options) {
                            const t = String(title || "");
                            const b = options && options.body ? String(options.body) : "";
                            if (window.__BCH_NOTIFY_ENABLED__ && !looksLikeCallText(t + " " + b)) {
                                lastNotifySentAt = Date.now();
                                emitProfileEvent("message", { title: t, body: b });
                            }
                            return Promise.resolve();
                        };
                        wrappedShow.__bch_wrapped__ = true;
                        ServiceWorkerRegistration.prototype.showNotification = wrappedShow;
                    }
                }
            } catch (e) {}

            try {
                if (typeof HTMLMediaElement !== 'undefined' && HTMLMediaElement.prototype && typeof HTMLMediaElement.prototype.play === 'function') {
                    const origMediaPlay = HTMLMediaElement.prototype.play;
                    if (!origMediaPlay.__bch_wrapped__) {
                        const wrappedPlay = function() {
                            if (!window.__BCH_NOTIFY_ENABLED__) {
                                const recentManual = (Date.now() - lastUserClickAt) < 1200;
                                if (!recentManual && (document.hidden || !this.controls)) {
                                    return Promise.resolve();
                                }
                            }
                            return origMediaPlay.apply(this, arguments);
                        };
                        wrappedPlay.__bch_wrapped__ = true;
                        HTMLMediaElement.prototype.play = wrappedPlay;
                    }
                }
            } catch (e) {}

            function parseTitleUnread() {
                let rawTitle = String(document.title || "");
                if (rawTitle.indexOf("__BCH_") === 0) {
                    rawTitle = String(window.__BCH_REAL_TITLE__ || "");
                }
                if (!rawTitle || rawTitle.indexOf("__BCH_") === 0) return -1;
                const m = rawTitle.match(/^\((\d+)\)|\s\((\d+)\)\s*$/);
                if (m) {
                    const n = parseInt(m[1] || m[2] || "0", 10);
                    return isFinite(n) ? Math.min(n, 999) : 0;
                }
                if (/có tin nhắn mới|new message/i.test(rawTitle)) return 1;
                return 0;
            }

            function readPlatformUnreadCount() {
                const titleNum = parseTitleUnread();
                if (titleNum < 0) return lastUnreadCount > 0 ? lastUnreadCount : 0;
                let domCount = 0;
                try {
                    if (PLAT_ID === 'zalo') {
                        const badges = document.querySelectorAll('#conversationListId .conv-unread, #conversationListId .tag-unread, .tab-main .tab-red-dot, .msg-item .conv-unread');
                        for (let i = 0; i < badges.length && i < 60; i++) {
                            const b = badges[i];
                            if (!b || b.offsetParent === null) continue;
                            const num = parseInt((b.textContent || "").replace(/\D+/g, ""), 10);
                            domCount += (isFinite(num) && num > 0) ? Math.min(num, 99) : 1;
                        }
                    } else if (PLAT_ID === 'telegram') {
                        const badges = document.querySelectorAll('.chatlist .dialog-subtitle-badge.unread:not(.is-muted), #folders-container .unread:not(.is-muted), .ChatList .Badge.unread:not(.muted)');
                        for (let i = 0; i < badges.length && i < 50; i++) {
                            const b = badges[i];
                            if (!b || b.offsetParent === null) continue;
                            const num = parseInt((b.textContent || "").replace(/\D+/g, ""), 10);
                            domCount += (isFinite(num) && num > 0) ? Math.min(num, 99) : 1;
                        }
                    } else if (PLAT_ID === 'messenger') {
                        const badges = document.querySelectorAll('[aria-label*="Mark as read" i], [aria-label*="Đánh dấu là đã đọc" i]');
                        domCount = Math.min(badges.length, 99);
                    } else if (PLAT_ID === 'whatsapp') {
                        const badges = document.querySelectorAll('span[aria-label*="unread message" i], span[aria-label*="tin nhắn chưa đọc" i]');
                        for (let i = 0; i < badges.length && i < 50; i++) {
                            const b = badges[i];
                            const num = parseInt((b.textContent || "").replace(/\D+/g, ""), 10);
                            domCount += (isFinite(num) && num > 0) ? Math.min(num, 99) : 1;
                        }
                    }
                } catch (e) {}
                return Math.max(titleNum, Math.min(domCount, 999));
            }

            function readTelegramChatDigest() {
                const out = [];
                try {
                    const items = document.querySelectorAll(
                        '.chatlist .chatlist-chat, .chatlist .dialog, #folders-container .chatlist-chat, .ChatList .chatlist-chat, .ChatList .dialog'
                    );
                    for (let i = 0; i < items.length && i < 60; i++) {
                        const el = items[i];
                        const titleEl = el.querySelector('.peer-title, .dialog-title, .user-title, .chat-title');
                        let name = titleEl ? String(titleEl.textContent || '').trim() : '';
                        if (!name) {
                            const al = el.getAttribute('aria-label') || '';
                            name = al.split(',')[0].trim();
                        }
                        if (!name) continue;
                        let key = el.getAttribute('data-peer-id') || el.getAttribute('data-chat-id') || '';
                        if (!key) key = 'name:' + name.toLowerCase();
                        const muted = el.classList.contains('is-muted')
                            || !!el.querySelector('.dialog-muted-icon, .peer-muted, .chat-muted, [class*="muted-icon"]');
                        let unread = 0;
                        if (!muted) {
                            const badgeEl = el.querySelector('.dialog-subtitle-badge, .unread, .Badge.unread');
                            if (badgeEl && !badgeEl.classList.contains('is-muted') && !badgeEl.classList.contains('muted')) {
                                const num = parseInt(String(badgeEl.textContent || '').replace(/\D+/g, ''), 10);
                                unread = (isFinite(num) && num > 0) ? Math.min(num, 999) : 1;
                            }
                        }
                        const prevEl = el.querySelector('.dialog-subtitle, .last-message, .chat-subtitle, .peer-subtitle');
                        const preview = prevEl
                            ? String(prevEl.textContent || '').replace(/\s+/g, ' ').trim().slice(0, 180)
                            : '';
                        out.push({ key: key, name: name.slice(0, 120), preview: preview, unread: unread, muted: muted });
                    }
                } catch (e) {}
                return out;
            }

            function pollPassiveStatus() {
                try {
                    pollTick++;
                    const unread = readPlatformUnreadCount();
                    const unreadChanged = unread !== lastUnreadCount;
                    if (unread !== lastUnreadCount) {
                        const increased = lastUnreadCount >= 0 && unread > lastUnreadCount;
                        lastUnreadCount = unread;
                        const justNotified = (Date.now() - lastNotifySentAt) < 2500;
                        if (PLAT_ID === 'telegram') {
                            emitProfileEvent("unread", { unread_count: unread, title: "", body: "" });
                        } else {
                            emitProfileEvent(increased && !justNotified ? "message" : "unread", {
                                unread_count: unread,
                                title: increased ? ("Có tin nhắn mới (" + unread + " chưa đọc)") : "",
                                body: ""
                            });
                        }
                    }

                    if (PLAT_ID === 'telegram' && (unreadChanged || !chatDigestInit || pollTick % 5 === 0)) {
                        const digest = readTelegramChatDigest();
                        for (let di = 0; di < digest.length; di++) {
                            const chat = digest[di];
                            const had = Object.prototype.hasOwnProperty.call(lastChatUnread, chat.key);
                            const prevUnread = had ? lastChatUnread[chat.key] : 0;
                            const isRecent = di < 5;
                            if (chatDigestInit && !chat.muted && chat.unread > prevUnread && (had || isRecent)) {
                                emitProfileEvent("message", {
                                    unread_count: unread,
                                    title: chat.name,
                                    body: chat.preview,
                                });
                            }
                            lastChatUnread[chat.key] = chat.unread;
                        }
                        chatDigestInit = true;
                    }
                } catch (e) {}
            }

            setInterval(pollPassiveStatus, 1600);
            setTimeout(pollPassiveStatus, 2200);
        })();
    "##;

    tpl.replace("__PROFILE_ID__", &pid_js)
        .replace("__PLATFORM_ID__", &plat_js)
        .replace("__IPC_NONCE__", &nonce_js)
        .replace(
            "__NOTIFY_ENABLED__",
            if notify_enabled { "true" } else { "false" },
        )
}

fn build_privacy_script(platform: &str, block_read: bool, block_typing: bool) -> String {
    let enabled = block_read || block_typing;
    let plat_js = serde_json::to_string(platform).unwrap_or_else(|_| "\"\"".into());
    format!(
        r#"
        (function() {{
            if (window.__BCH_PRIVACY_SCRIPT__) return;
            window.__BCH_PRIVACY_SCRIPT__ = true;
            window.__BCH_PRIVACY__ = {{ enabled: {enabled}, read: {block_read}, typing: {block_typing} }};
            try {{
                const saved = JSON.parse(sessionStorage.getItem('__bch_privacy') || 'null');
                if (saved && typeof saved === 'object') {{
                    window.__BCH_PRIVACY__ = {{ enabled: !!(saved.read || saved.typing), read: !!saved.read, typing: !!saved.typing }};
                }}
            }} catch (e) {{}}

            function isBlocked(url, body) {{
                if (!window.__BCH_PRIVACY__ || !window.__BCH_PRIVACY__.enabled) return false;
                const u = String(url || '').toLowerCase();
                const b = String(body || '').toLowerCase();
                const plat = {plat_js};
                const readKeys = ['markread', 'mark_read', 'readreceipt', 'read_receipt', 'readhistory', 'seenmessages'];
                const typingKeys = ['typing', 'settyping', 'set_typing', 'istyping'];
                let blocked = false;
                if (window.__BCH_PRIVACY__.read) {{
                    for (const k of readKeys) {{
                        if (u.includes(k) || b.includes(k)) {{ blocked = true; break; }}
                    }}
                }}
                if (!blocked && window.__BCH_PRIVACY__.typing) {{
                    for (const k of typingKeys) {{
                        if (u.includes(k) || b.includes(k)) {{ blocked = true; break; }}
                    }}
                }}
                if (plat === 'messenger') {{
                    if (window.__BCH_PRIVACY__.read && (b.includes('markthreadasread') || b.includes('mark_thread_as_read'))) blocked = true;
                    if (window.__BCH_PRIVACY__.typing && (b.includes('settypingindicator') || b.includes('set_typing_indicator'))) blocked = true;
                }}
                if (plat === 'zalo') {{
                    if (window.__BCH_PRIVACY__.read && (u.includes('/seen') || u.includes('zalo.me/api/seen'))) blocked = true;
                    if (window.__BCH_PRIVACY__.typing && (u.includes('typing'))) blocked = true;
                }}
                return blocked;
            }}

            try {{
                const origFetch = window.fetch;
                window.fetch = function(input, init) {{
                    try {{
                        const url = (typeof input === 'string') ? input : (input && input.url) ? input.url : '';
                        const body = init && init.body ? init.body : '';
                        if (isBlocked(url, body)) {{
                            return Promise.resolve(new Response('{{}}', {{ status: 200, headers: {{ 'Content-Type': 'application/json' }} }}));
                        }}
                    }} catch (e) {{}}
                    return origFetch.apply(this, arguments);
                }};
            }} catch (e) {{}}

            try {{
                const origOpen = XMLHttpRequest.prototype.open;
                const origSend = XMLHttpRequest.prototype.send;
                XMLHttpRequest.prototype.open = function(method, url) {{
                    this.__bch_url = url;
                    if (this.__bch_faked) {{
                        this.__bch_faked = false;
                        try {{
                            delete this.readyState; delete this.status; delete this.statusText;
                            delete this.responseText; delete this.response;
                        }} catch (e) {{}}
                    }}
                    return origOpen.apply(this, arguments);
                }};
                XMLHttpRequest.prototype.send = function(body) {{
                    try {{
                        if (isBlocked(this.__bch_url, body)) {{
                            const xhr = this;
                            xhr.__bch_faked = true;
                            try {{
                                Object.defineProperty(xhr, 'readyState', {{ value: 4, configurable: true }});
                                Object.defineProperty(xhr, 'status', {{ value: 200, configurable: true }});
                                Object.defineProperty(xhr, 'statusText', {{ value: 'OK', configurable: true }});
                                Object.defineProperty(xhr, 'responseText', {{ value: '{{}}', configurable: true }});
                                Object.defineProperty(xhr, 'response', {{ value: '{{}}', configurable: true }});
                            }} catch (e) {{}}
                            setTimeout(function () {{
                                try {{ xhr.dispatchEvent(new Event('readystatechange')); }} catch (e) {{}}
                                try {{ xhr.dispatchEvent(new ProgressEvent('load')); }} catch (e) {{}}
                                try {{ xhr.dispatchEvent(new ProgressEvent('loadend')); }} catch (e) {{}}
                            }}, 0);
                            return;
                        }}
                    }} catch (e) {{}}
                    return origSend.apply(this, arguments);
                }};
            }} catch (e) {{}}

            try {{
                const origBeacon = navigator.sendBeacon;
                navigator.sendBeacon = function(url, data) {{
                    try {{
                        if (isBlocked(url, data)) return true;
                    }} catch (e) {{}}
                    return origBeacon.apply(this, arguments);
                }};
            }} catch (e) {{}}

            try {{
                const OrigWS = window.WebSocket;
                function WrappedWS(url, protocols) {{
                    const ws = protocols ? new OrigWS(url, protocols) : new OrigWS(url);
                    const origSend = ws.send.bind(ws);
                    ws.send = function(data) {{
                        try {{
                            const s = (typeof data === 'string') ? data : '';
                            if (s && isBlocked(url, s)) return;
                        }} catch (e) {{}}
                        return origSend(data);
                    }};
                    return ws;
                }}
                WrappedWS.prototype = OrigWS.prototype;
                try {{ Object.setPrototypeOf(WrappedWS, OrigWS); }} catch (e) {{}}
                try {{
                    ['CONNECTING', 'OPEN', 'CLOSING', 'CLOSED'].forEach(function (k) {{
                        WrappedWS[k] = OrigWS[k];
                    }});
                }} catch (e) {{}}
                window.WebSocket = WrappedWS;
            }} catch (e) {{}}
        }})();
        "#,
        enabled = enabled,
        block_read = block_read,
        block_typing = block_typing,
        plat_js = plat_js
    )
}
