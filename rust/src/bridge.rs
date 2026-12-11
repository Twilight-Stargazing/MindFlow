// Cầu nối JS <-> Rust: dựng window.pywebview.api giống pywebview.
// JS gọi api.<method>(...args) -> Promise; gửi IPC {id, method, args};
// Rust trả lời bằng evaluate_script gọi window.__mfResolve(id, result).

/// JS shim: định nghĩa window.pywebview.api và cơ chế promise/IPC.
pub const SHIM: &str = r#"
(function () {
  if (window.pywebview && window.pywebview.api) return;
  var seq = 0, pending = {};
  window.__mfResolve = function (id, result) {
    var p = pending[id];
    if (!p) return;
    delete pending[id];
    if (result && result.__mfError) p.reject(new Error(result.__mfError));
    else p.resolve(result);
  };
  var methods = ['init','set_state','new_map','open_file','save','autosave','history',
    'restore','import_file','open_link','choose_sync_dir','find_sync_dir','clear_sync_dir',
    'list_sync','export_opml','set_settings','check_update_now','start_update',
    'dismiss_update','create_shortcut','get_recent'];
  var api = {};
  methods.forEach(function (m) {
    api[m] = function () {
      var args = Array.prototype.slice.call(arguments);
      var id = ++seq;
      return new Promise(function (resolve, reject) {
        pending[id] = { resolve: resolve, reject: reject };
        try {
          window.ipc.postMessage(JSON.stringify({ id: id, method: m, args: args }));
        } catch (e) {
          delete pending[id];
          reject(new Error('IPC lỗi: ' + e));
        }
      });
    };
  });
  window.pywebview = window.pywebview || {};
  window.pywebview.api = api;
  // pywebview phát sự kiện này khi api sẵn sàng; UI chờ nó để boot.
  setTimeout(function () {
    window.dispatchEvent(new Event('pywebviewready'));
  }, 0);
})();
"#;

/// Tạo câu lệnh evaluate_script để trả kết quả cho JS (đúng request id của JS).
pub fn resolve_script(req_id: u64, result: &serde_json::Value) -> String {
    let payload = serde_json::to_string(&serde_json::json!([req_id, result]))
        .unwrap_or_else(|_| "[0,null]".into());
    format!("window.__mfResolve.apply(null,{payload});")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn resolve_script_shape() {
        let js = resolve_script(5, &json!({"ok": true, "path": "a/b.mmap"}));
        assert!(js.contains("__mfResolve"));
        assert!(js.contains("[5,"));
        assert!(js.contains("a/b.mmap"));
    }

    #[test]
    fn custom_protocol_uri_parses_for_ipc() {
        // wry dựng http::Request từ Source URL; URI phải parse được, nếu không IPC bị bỏ.
        let u = "mindflow://localhost/index.html";
        let uri: Result<wry::http::Uri, _> = u.parse();
        assert!(uri.is_ok(), "URI không parse được: {uri:?}");
    }
}
