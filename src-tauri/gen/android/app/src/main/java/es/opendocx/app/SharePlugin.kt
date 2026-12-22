package es.opendocx.app

import android.app.Activity
import android.content.ClipData
import android.content.Intent
import android.net.Uri
import androidx.core.content.FileProvider
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import java.io.File

@InvokeArg
class SavedFileArgs {
  lateinit var path: String
  lateinit var mime: String
  lateinit var title: String
  var text: String = ""
}

// opendocx: the system share and «open with» screens for a file the app has
// just saved. The output folder is private (Android/data/…), so the other app
// gets a read-only content:// address of that one file. Called only from Rust
// (src-tauri/src/saved.rs), which checks that opendocx wrote the file.
@TauriPlugin
class SharePlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun share(invoke: Invoke) {
    show(invoke) { uri, args ->
      Intent(Intent.ACTION_SEND).apply {
        type = args.mime
        putExtra(Intent.EXTRA_STREAM, uri)
        putExtra(Intent.EXTRA_SUBJECT, args.title)
        if (args.text.isNotBlank()) putExtra(Intent.EXTRA_TEXT, args.text)
      }
    }
  }

  @Command
  fun view(invoke: Invoke) {
    show(invoke) { uri, args ->
      Intent(Intent.ACTION_VIEW).apply { setDataAndType(uri, args.mime) }
    }
  }

  private fun show(invoke: Invoke, build: (Uri, SavedFileArgs) -> Intent) {
    try {
      val args = invoke.parseArgs(SavedFileArgs::class.java)
      val file = File(args.path)
      val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.fileprovider", file)
      val intent = build(uri, args).apply {
        clipData = ClipData.newRawUri(args.title, uri)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
      }
      activity.startActivity(Intent.createChooser(intent, args.title))
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message ?: "cannot show the file")
    }
  }
}
