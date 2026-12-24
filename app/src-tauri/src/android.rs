//! Android platform bridge (JNI): storage permissions & paths, safe file opening through
//! FileProvider, content:// URI reads/writes (the system pickers return content URIs) and the
//! system clipboard.
//!
//! Everything here runs on the Android app process. `ndk_context` is initialized by Tao before
//! the app starts; the application `Context` is enough for paths, ContentResolver, ClipboardManager
//! and starting activities (permission requests go through the activity via `with_webview`).

use jni::objects::{JByteArray, JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use serde::Serialize;
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

pub const DOWNLOAD_DIR_ENV: &str = "PRISM_DOWNLOAD_DIR";

fn with_env<R>(
    f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>,
) -> Result<R, String> {
    let ctx = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.map_err(|e| e.to_string())?;
    let mut guard = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let env: &mut JNIEnv = &mut guard;
    // The context reference is owned by ndk-context for the process lifetime: don't let
    // JObject's Drop delete it as a local reference.
    let context =
        ManuallyDrop::new(unsafe { JObject::from_raw(ctx.context() as jni::sys::jobject) });
    f(env, &context).map_err(|e| e.to_string())
}

fn call_string(
    env: &mut JNIEnv,
    obj: &JObject,
    method: &str,
    sig: &str,
    args: &[JValue],
) -> jni::errors::Result<String> {
    let value = env.call_method(obj, method, sig, args)?;
    let obj = value.l()?;
    to_rust_string(env, &obj)
}

fn to_rust_string(env: &mut JNIEnv, obj: &JObject) -> jni::errors::Result<String> {
    if obj.is_null() {
        return Ok(String::new());
    }
    let js: &JString = obj.into();
    let s = env.get_string(js)?;
    Ok(String::from(s))
}

fn sdk_int(env: &mut JNIEnv) -> jni::errors::Result<i32> {
    let class = env.find_class("android/os/Build$VERSION")?;
    let v = env.get_static_field(class, "SDK_INT", "I")?;
    v.i()
}

fn package_name(env: &mut JNIEnv, context: &JObject) -> jni::errors::Result<String> {
    call_string(env, context, "getPackageName", "()Ljava/lang/String;", &[])
}

fn absolute_path(env: &mut JNIEnv, file: &JObject) -> jni::errors::Result<Option<String>> {
    if file.is_null() {
        return Ok(None);
    }
    let path = call_string(env, file, "getAbsolutePath", "()Ljava/lang/String;", &[])?;
    Ok((!path.is_empty()).then_some(path))
}

fn public_download_root(env: &mut JNIEnv) -> jni::errors::Result<Option<PathBuf>> {
    let env_cls = env.find_class("android/os/Environment")?;
    let dir = env.new_string("Download")?;
    let file = env
        .call_static_method(
            env_cls,
            "getExternalStoragePublicDirectory",
            "(Ljava/lang/String;)Ljava/io/File;",
            &[JValue::Object(&dir)],
        )?
        .l()?;
    Ok(absolute_path(env, &file)?.map(PathBuf::from))
}

fn app_external_download_root(
    env: &mut JNIEnv,
    context: &JObject,
) -> jni::errors::Result<Option<PathBuf>> {
    let dir = env.new_string("Download")?;
    let file = env
        .call_method(
            context,
            "getExternalFilesDir",
            "(Ljava/lang/String;)Ljava/io/File;",
            &[JValue::Object(&dir)],
        )?
        .l()?;
    Ok(absolute_path(env, &file)?.map(PathBuf::from))
}

fn public_download_dir(env: &mut JNIEnv) -> jni::errors::Result<Option<PathBuf>> {
    Ok(public_download_root(env)?.map(|p| p.join("Prism")))
}

fn app_download_dir(env: &mut JNIEnv, context: &JObject) -> jni::errors::Result<Option<PathBuf>> {
    Ok(app_external_download_root(env, context)?.map(|p| p.join("Prism")))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStatus {
    /// Broad storage access (All files access on API 30+, legacy read/write storage below).
    pub all_files: bool,
    pub sdk: i32,
    pub public_download: String,
    pub app_download: String,
    pub default_download: String,
}

fn storage_granted(env: &mut JNIEnv, context: &JObject, sdk: i32) -> jni::errors::Result<bool> {
    if sdk >= 30 {
        let env_cls = env.find_class("android/os/Environment")?;
        let granted = env
            .call_static_method(env_cls, "isExternalStorageManager", "()Z", &[])?
            .z()?;
        return Ok(granted);
    }
    let perm = env.new_string("android.permission.WRITE_EXTERNAL_STORAGE")?;
    let res = env
        .call_method(
            context,
            "checkSelfPermission",
            "(Ljava/lang/String;)I",
            &[JValue::Object(&perm)],
        )?
        .i()?;
    Ok(res == 0)
}

fn choose_download_dir(
    env: &mut JNIEnv,
    context: &JObject,
    sdk: i32,
) -> jni::errors::Result<(StorageStatus, PathBuf)> {
    let public = public_download_dir(env)?;
    let app = app_download_dir(env, context)?;
    let granted = storage_granted(env, context, sdk)?;
    let fallback = prism_core::paths::data_dir().join("Downloads");
    let chosen = if granted {
        public.clone().unwrap_or_else(|| fallback.clone())
    } else {
        app.clone().unwrap_or_else(|| fallback.clone())
    };
    let status = StorageStatus {
        all_files: granted,
        sdk,
        public_download: public
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
        app_download: app
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
        default_download: chosen.to_string_lossy().into_owned(),
    };
    Ok((status, chosen))
}

/// Recomputes the default download folder from the current permission state and publishes it
/// to `prism-core` through `PRISM_DOWNLOAD_DIR`.
pub fn refresh_download_env() -> StorageStatus {
    match with_env(|env, context| {
        let sdk = sdk_int(env)?;
        let (status, chosen) = choose_download_dir(env, context, sdk)?;
        Ok((status, chosen))
    }) {
        Ok((status, chosen)) => {
            let _ = std::fs::create_dir_all(&chosen);
            // SAFETY: called from the Tauri setup/command thread; environment access is only a
            // lookup in prism-core, and a racing read sees one of the two valid paths.
            unsafe {
                std::env::set_var(DOWNLOAD_DIR_ENV, &chosen);
            }
            tracing::info!(
                "Android storage: allFiles={} sdk={} download={}",
                status.all_files,
                status.sdk,
                chosen.display()
            );
            status
        }
        Err(e) => {
            tracing::warn!("Android storage paths unavailable: {e}");
            let fallback = prism_core::paths::data_dir().join("Downloads");
            let _ = std::fs::create_dir_all(&fallback);
            unsafe {
                std::env::set_var(DOWNLOAD_DIR_ENV, &fallback);
            }
            StorageStatus {
                all_files: false,
                sdk: 0,
                public_download: String::new(),
                app_download: String::new(),
                default_download: fallback.to_string_lossy().into_owned(),
            }
        }
    }
}

pub fn storage_status() -> StorageStatus {
    refresh_download_env()
}

/// Opens the system settings page for All files access (API 30+) or asks for the legacy
/// storage permission (API 24–29) on the activity.
pub fn request_storage_access(app: &AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window is not ready".to_string())?;
    let sdk = with_env(|env, _| sdk_int(env))?;
    window
        .with_webview(move |webview| {
            webview.jni_handle().exec(move |env, activity, _| {
                if let Err(e) = request_storage_inner(env, activity, sdk) {
                    tracing::warn!("could not request storage access: {e}");
                }
            });
        })
        .map_err(|e| e.to_string())
}

fn request_storage_inner(
    env: &mut JNIEnv,
    activity: &JObject,
    sdk: i32,
) -> jni::errors::Result<()> {
    if sdk >= 30 {
        let pkg = call_string(env, activity, "getPackageName", "()Ljava/lang/String;", &[])?;
        let action = env.new_string("android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION")?;
        let uri_cls = env.find_class("android/net/Uri")?;
        let pkg_uri = env.new_string(format!("package:{pkg}"))?;
        let uri = env
            .call_static_method(
                uri_cls,
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&pkg_uri)],
            )?
            .l()?;
        let intent_cls = env.find_class("android/content/Intent")?;
        let intent = env.new_object(
            &intent_cls,
            "(Ljava/lang/String;Landroid/net/Uri;)V",
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        if env
            .call_method(
                activity,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&intent)],
            )
            .is_err()
        {
            env.exception_clear()?;
            let all = env.new_string("android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION")?;
            let generic = env.new_object(
                &intent_cls,
                "(Ljava/lang/String;)V",
                &[JValue::Object(&all)],
            )?;
            env.call_method(
                activity,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&generic)],
            )?;
        }
    } else {
        let string_cls = env.find_class("java/lang/String")?;
        let perms = env.new_object_array(2, string_cls, JObject::null())?;
        let read = env.new_string("android.permission.READ_EXTERNAL_STORAGE")?;
        let write = env.new_string("android.permission.WRITE_EXTERNAL_STORAGE")?;
        env.set_object_array_element(&perms, 0, &read)?;
        env.set_object_array_element(&perms, 1, &write)?;
        env.call_method(
            activity,
            "requestPermissions",
            "([Ljava/lang/String;I)V",
            &[JValue::Object(&perms), JValue::Int(4711)],
        )?;
    }
    Ok(())
}

// ----- content:// file access ----------------------------------------------------------------

pub fn is_content_uri(path: &str) -> bool {
    path.starts_with("content://")
}

fn parse_uri<'local>(env: &mut JNIEnv<'local>, uri: &str) -> jni::errors::Result<JObject<'local>> {
    let uri_cls = env.find_class("android/net/Uri")?;
    let s = env.new_string(uri)?;
    env.call_static_method(
        uri_cls,
        "parse",
        "(Ljava/lang/String;)Landroid/net/Uri;",
        &[JValue::Object(&s)],
    )?
    .l()
}

fn content_resolver<'local>(
    env: &mut JNIEnv<'local>,
    context: &JObject,
) -> jni::errors::Result<JObject<'local>> {
    env.call_method(
        context,
        "getContentResolver",
        "()Landroid/content/ContentResolver;",
        &[],
    )?
    .l()
}

fn read_uri(env: &mut JNIEnv, context: &JObject, uri_str: &str) -> jni::errors::Result<Vec<u8>> {
    let resolver = content_resolver(env, context)?;
    let uri = parse_uri(env, uri_str)?;
    let stream = env
        .call_method(
            &resolver,
            "openInputStream",
            "(Landroid/net/Uri;)Ljava/io/InputStream;",
            &[JValue::Object(&uri)],
        )?
        .l()?;
    if stream.is_null() {
        return Err(jni::errors::Error::NullPtr("openInputStream"));
    }
    let baos_cls = env.find_class("java/io/ByteArrayOutputStream")?;
    let baos = env.new_object(&baos_cls, "()V", &[])?;
    let buf = env.new_byte_array(64 * 1024)?;
    loop {
        let n = env
            .call_method(&stream, "read", "([B)I", &[JValue::Object(&buf)])?
            .i()?;
        if n < 0 {
            break;
        }
        if n > 0 {
            env.call_method(
                &baos,
                "write",
                "([BII)V",
                &[JValue::Object(&buf), JValue::Int(0), JValue::Int(n)],
            )?;
        }
    }
    env.call_method(&stream, "close", "()V", &[])?;
    let arr = env.call_method(&baos, "toByteArray", "()[B", &[])?.l()?;
    let arr = JByteArray::from(arr);
    env.convert_byte_array(&arr)
}

fn write_uri(
    env: &mut JNIEnv,
    context: &JObject,
    uri_str: &str,
    bytes: &[u8],
) -> jni::errors::Result<()> {
    let resolver = content_resolver(env, context)?;
    let uri = parse_uri(env, uri_str)?;
    let mode = env.new_string("wt")?;
    let out = env
        .call_method(
            &resolver,
            "openOutputStream",
            "(Landroid/net/Uri;Ljava/lang/String;)Ljava/io/OutputStream;",
            &[JValue::Object(&uri), JValue::Object(&mode)],
        )?
        .l()?;
    if out.is_null() {
        return Err(jni::errors::Error::NullPtr("openOutputStream"));
    }
    let arr = env.byte_array_from_slice(bytes)?;
    env.call_method(&out, "write", "([B)V", &[JValue::Object(&arr)])?;
    env.call_method(&out, "flush", "()V", &[])?;
    env.call_method(&out, "close", "()V", &[])?;
    Ok(())
}

pub fn read_file(path: &str) -> Result<Vec<u8>, String> {
    if is_content_uri(path) {
        with_env(|env, context| read_uri(env, context, path))
    } else {
        std::fs::read(path).map_err(|e| e.to_string())
    }
}

pub fn write_file(path: &str, bytes: &[u8]) -> Result<(), String> {
    if is_content_uri(path) {
        with_env(|env, context| write_uri(env, context, path, bytes))
    } else {
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    }
}

/// File name of a path or content URI (used to validate extensions of picked files).
pub fn display_name(path: &str) -> String {
    if !is_content_uri(path) {
        return std::path::Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    with_env(|env, context| {
        // Tauri's own helper is a Java plugin; a quick last-segment lookup is enough for
        // extension checks, and the provider query below covers encoded document IDs.
        let resolver = content_resolver(env, context)?;
        let uri = parse_uri(env, path)?;
        let cursor = env
            .call_method(
                &resolver,
                "query",
                "(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
                &[
                    JValue::Object(&uri),
                    JValue::Object(&JObject::null()),
                    JValue::Object(&JObject::null()),
                    JValue::Object(&JObject::null()),
                    JValue::Object(&JObject::null()),
                ],
            )?
            .l()?;
        if !cursor.is_null() {
            let cols = env.new_string("_display_name")?;
            let idx = env
                .call_method(
                    &cursor,
                    "getColumnIndex",
                    "(Ljava/lang/String;)I",
                    &[JValue::Object(&cols)],
                )?
                .i()?;
            let name = if idx >= 0
                && env
                    .call_method(&cursor, "moveToFirst", "()Z", &[])?
                    .z()?
            {
                call_string(
                    env,
                    &cursor,
                    "getString",
                    "(I)Ljava/lang/String;",
                    &[JValue::Int(idx)],
                )
                .unwrap_or_default()
            } else {
                String::new()
            };
            let _ = env.call_method(&cursor, "close", "()V", &[]);
            if !name.is_empty() {
                return Ok(name);
            }
        }
        Ok(percent_decode(path.rsplit('/').next().unwrap_or("")))
    })
    .unwrap_or_else(|_| {
        percent_decode(path.rsplit('/').next().unwrap_or(""))
    })
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((h << 4) | l);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

// ----- opening files and folders -------------------------------------------------------------

fn mime_for(env: &mut JNIEnv, path: &str) -> jni::errors::Result<String> {
    let ext = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext.is_empty() {
        return Ok("*/*".into());
    }
    let map = env
        .call_static_method(
            "android/webkit/MimeTypeMap",
            "getSingleton",
            "()Landroid/webkit/MimeTypeMap;",
            &[],
        )?
        .l()?;
    let ext_s = env.new_string(ext)?;
    let mime = call_string(
        env,
        &map,
        "getMimeTypeFromExtension",
        "(Ljava/lang/String;)Ljava/lang/String;",
        &[JValue::Object(&ext_s)],
    )?;
    Ok(if mime.is_empty() { "*/*".into() } else { mime })
}

fn start_view(
    env: &mut JNIEnv,
    context: &JObject,
    uri: &JObject,
    mime: &str,
) -> jni::errors::Result<()> {
    let intent_cls = env.find_class("android/content/Intent")?;
    let action = env.new_string("android.intent.action.VIEW")?;
    let intent = env.new_object(
        &intent_cls,
        "(Ljava/lang/String;)V",
        &[JValue::Object(&action)],
    )?;
    let mime_s = env.new_string(mime)?;
    env.call_method(
        &intent,
        "setDataAndType",
        "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(uri), JValue::Object(&mime_s)],
    )?;
    // FLAG_GRANT_READ_URI_PERMISSION | FLAG_ACTIVITY_NEW_TASK
    env.call_method(
        &intent,
        "addFlags",
        "(I)Landroid/content/Intent;",
        &[JValue::Int(1 | 0x1000_0000)],
    )?;
    if let Err(e) = env.call_method(
        context,
        "startActivity",
        "(Landroid/content/Intent;)V",
        &[JValue::Object(&intent)],
    ) {
        let _ = env.exception_clear();
        return Err(e);
    }
    Ok(())
}

fn open_with_mime(
    env: &mut JNIEnv,
    context: &JObject,
    uri: &JObject,
    mime: &str,
) -> jni::errors::Result<()> {
    if start_view(env, context, uri, mime).is_ok() {
        return Ok(());
    }
    if mime != "*/*" {
        if start_view(env, context, uri, "*/*").is_ok() {
            return Ok(());
        }
    }
    // Last resort: the generic chooser, so the user can pick an app.
    let intent_cls = env.find_class("android/content/Intent")?;
    let action = env.new_string("android.intent.action.VIEW")?;
    let intent = env.new_object(
        &intent_cls,
        "(Ljava/lang/String;)V",
        &[JValue::Object(&action)],
    )?;
    let mime_s = env.new_string(mime)?;
    env.call_method(
        &intent,
        "setDataAndType",
        "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(uri), JValue::Object(&mime_s)],
    )?;
    env.call_method(
        &intent,
        "addFlags",
        "(I)Landroid/content/Intent;",
        &[JValue::Int(1 | 0x1000_0000)],
    )?;
    let chooser = env
        .call_static_method(
            "android/content/Intent",
            "createChooser",
            "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
            &[JValue::Object(&intent), JValue::Object(&JObject::null())],
        )?
        .l()?;
    env.call_method(
        context,
        "startActivity",
        "(Landroid/content/Intent;)V",
        &[JValue::Object(&chooser)],
    )?;
    Ok(())
}

fn content_mime(env: &mut JNIEnv, context: &JObject, uri: &JObject) -> String {
    let resolver = match content_resolver(env, context) {
        Ok(r) => r,
        Err(_) => return "*/*".into(),
    };
    match call_string(
        env,
        &resolver,
        "getType",
        "(Landroid/net/Uri;)Ljava/lang/String;",
        &[JValue::Object(uri)],
    ) {
        Ok(mime) if !mime.is_empty() => mime,
        _ => "*/*".into(),
    }
}

fn open_file(env: &mut JNIEnv, context: &JObject, path: &str) -> jni::errors::Result<()> {
    if is_content_uri(path) {
        let uri = parse_uri(env, path)?;
        let mime = content_mime(env, context, &uri);
        return open_with_mime(env, context, &uri, &mime);
    }
    let package = package_name(env, context)?;
    let authority = format!("{package}.fileprovider");
    let file_cls = env.find_class("java/io/File")?;
    let path_s = env.new_string(path)?;
    let file = env.new_object(
        file_cls,
        "(Ljava/lang/String;)V",
        &[JValue::Object(&path_s)],
    )?;
    let loader = env
        .call_method(context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let class_name = env.new_string("androidx/core/content/FileProvider")?;
    let provider_cls = JClass::from(
        env.call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&class_name)],
        )?
        .l()?,
    );
    let authority_s = env.new_string(authority)?;
    let uri = env
        .call_static_method(
            provider_cls,
            "getUriForFile",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/io/File;)Landroid/net/Uri;",
            &[
                JValue::Object(context),
                JValue::Object(&authority_s),
                JValue::Object(&file),
            ],
        )?
        .l()?;
    let mime = mime_for(env, path).unwrap_or_else(|_| "*/*".into());
    open_with_mime(env, context, &uri, &mime)
}

fn open_folder(env: &mut JNIEnv, context: &JObject, path: &str) -> jni::errors::Result<()> {
    let env_cls = env.find_class("android/os/Environment")?;
    let root_file = env
        .call_static_method(
            env_cls,
            "getExternalStorageDirectory",
            "()Ljava/io/File;",
            &[],
        )?
        .l()?;
    let root = absolute_path(env, &root_file)?.unwrap_or_default();
    let rel = std::path::Path::new(path)
        .strip_prefix(&root)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .filter(|r| !r.is_empty() && !r.starts_with("Android/") && r != "Android")
        .ok_or_else(|| jni::errors::Error::NullPtr("folder is in private storage"))?;
    let doc_id = percent_encode(&format!("primary:{rel}"));
    let uri_str = format!("content://com.android.externalstorage.documents/document/{doc_id}");
    let uri = parse_uri(env, &uri_str)?;
    start_view(env, context, &uri, "vnd.android.document/directory")
}

pub fn open_path(path: &str) -> Result<(), String> {
    with_env(|env, context| {
        let p = std::path::Path::new(path);
        if !is_content_uri(path) && !p.exists() {
            return Err(jni::errors::Error::NullPtr("file not found"));
        }
        if !is_content_uri(path) && p.is_dir() {
            open_folder(env, context, path)
        } else {
            open_file(env, context, path)
        }
    })
}

/// "Show in folder": tries the containing folder in the system file manager; if the folder is
/// in Prism's private storage (not reachable by other apps), falls back to opening the file.
pub fn reveal_path(path: &str) -> Result<(), String> {
    let p = std::path::Path::new(path);
    if is_content_uri(path) {
        return open_path(path);
    }
    if !p.exists() {
        return Err("The path isn’t there any more".into());
    }
    let dir = if p.is_dir() {
        Some(p)
    } else {
        p.parent().filter(|d| d.is_dir())
    };
    if let Some(dir) = dir
        && open_path(&dir.to_string_lossy()).is_ok()
    {
        return Ok(());
    }
    if p.is_file() {
        return open_path(path);
    }
    Err("This folder is in Prism's private storage; grant All files access in Settings to use shared folders".into())
}

// ----- clipboard -----------------------------------------------------------------------------

fn clipboard_manager<'local>(
    env: &mut JNIEnv<'local>,
    context: &JObject,
) -> jni::errors::Result<JObject<'local>> {
    let service = env.new_string("clipboard")?;
    env.call_method(
        context,
        "getSystemService",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        &[JValue::Object(&service)],
    )?
    .l()
}

pub fn clipboard_read() -> Result<String, String> {
    with_env(|env, context| {
        let cm = clipboard_manager(env, context)?;
        if cm.is_null() {
            return Ok(String::new());
        }
        let clip = env
            .call_method(&cm, "getPrimaryClip", "()Landroid/content/ClipData;", &[])?
            .l()?;
        if clip.is_null() {
            return Ok(String::new());
        }
        let count = env.call_method(&clip, "getItemCount", "()I", &[])?.i()?;
        if count <= 0 {
            return Ok(String::new());
        }
        let item = env
            .call_method(
                &clip,
                "getItemAt",
                "(I)Landroid/content/ClipData$Item;",
                &[JValue::Int(0)],
            )?
            .l()?;
        if item.is_null() {
            return Ok(String::new());
        }
        let text = env
            .call_method(
                &item,
                "coerceToText",
                "(Landroid/content/Context;)Ljava/lang/CharSequence;",
                &[JValue::Object(context)],
            )?
            .l()?;
        if text.is_null() {
            return Ok(String::new());
        }
        call_string(env, &text, "toString", "()Ljava/lang/String;", &[])
    })
}

pub fn clipboard_write(text: &str) -> Result<(), String> {
    with_env(|env, context| {
        let cm = clipboard_manager(env, context)?;
        if cm.is_null() {
            return Ok(());
        }
        let label = env.new_string("text")?;
        let text_s = env.new_string(text)?;
        let clip_cls = env.find_class("android/content/ClipData")?;
        let clip = env
            .call_static_method(
                clip_cls,
                "newPlainText",
                "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                &[JValue::Object(&label), JValue::Object(&text_s)],
            )?
            .l()?;
        env.call_method(
            &cm,
            "setPrimaryClip",
            "(Landroid/content/ClipData;)V",
            &[JValue::Object(&clip)],
        )?;
        Ok(())
    })
}
