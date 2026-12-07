package top.pickstars.modo

import android.app.*
import android.content.Intent
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.*
import org.json.JSONObject

class SystemMediaService : Service() {
  companion object { var dispatch: ((String, Long) -> Unit)? = null }
  private lateinit var session: MediaSession
  private var foreground = false
  private var artworkUrl = ""
  private var artwork: android.graphics.Bitmap? = null
  private var latestState: String? = null
  private val artworkWorker = java.util.concurrent.Executors.newSingleThreadExecutor()
  private var destroyed = false
  override fun onBind(intent: Intent?) = null
  override fun onCreate() {
    super.onCreate()
    if (Build.VERSION.SDK_INT >= 26) getSystemService(NotificationManager::class.java).createNotificationChannel(NotificationChannel("playback", "音乐播放", NotificationManager.IMPORTANCE_LOW))
    session = MediaSession(this, "MODO").apply {
      setPlaybackToLocal(android.media.AudioAttributes.Builder()
        .setUsage(android.media.AudioAttributes.USAGE_MEDIA)
        .setContentType(android.media.AudioAttributes.CONTENT_TYPE_MUSIC).build())
      setFlags(MediaSession.FLAG_HANDLES_MEDIA_BUTTONS or MediaSession.FLAG_HANDLES_TRANSPORT_CONTROLS)
      setSessionActivity(PendingIntent.getActivity(this@SystemMediaService, 0, Intent(this@SystemMediaService, MainActivity::class.java), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE))
      setCallback(object : MediaSession.Callback() {
        override fun onMediaButtonEvent(mediaButtonIntent: Intent): Boolean {
          @Suppress("DEPRECATION")
          val key = mediaButtonIntent.getParcelableExtra<android.view.KeyEvent>(Intent.EXTRA_KEY_EVENT)
          if (key?.action != android.view.KeyEvent.ACTION_DOWN) return true
          val action = when (key.keyCode) {
            android.view.KeyEvent.KEYCODE_MEDIA_PLAY -> "play"
            android.view.KeyEvent.KEYCODE_MEDIA_PAUSE, android.view.KeyEvent.KEYCODE_MEDIA_STOP -> "pause"
            android.view.KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE, android.view.KeyEvent.KEYCODE_HEADSETHOOK -> if (controller.playbackState?.state == PlaybackState.STATE_PLAYING) "pause" else "play"
            android.view.KeyEvent.KEYCODE_MEDIA_NEXT -> "nexttrack"
            android.view.KeyEvent.KEYCODE_MEDIA_PREVIOUS -> "previoustrack"
            else -> return super.onMediaButtonEvent(mediaButtonIntent)
          }
          dispatch?.invoke(action, 0)
          return true
        }
        override fun onPlay() { dispatch?.invoke("play", 0) }
        override fun onPause() { dispatch?.invoke("pause", 0) }
        override fun onSkipToNext() { dispatch?.invoke("nexttrack", 0) }
        override fun onSkipToPrevious() { dispatch?.invoke("previoustrack", 0) }
        override fun onSeekTo(pos: Long) { dispatch?.invoke("seekto", pos) }
        override fun onStop() { dispatch?.invoke("pause", 0); stopSelf() }
      })
      isActive = true
    }
  }
  private fun action(name: String): PendingIntent = PendingIntent.getService(this, name.hashCode(), Intent(this, SystemMediaService::class.java).setAction(name), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    val command = intent?.action
    if (command != null) { dispatch?.invoke(command, 0); return START_NOT_STICKY }
    val raw = intent?.getStringExtra("state") ?: return START_NOT_STICKY
    val state = try { JSONObject(raw) } catch (_: Exception) { stopSelf(); return START_NOT_STICKY }
    if (!state.optBoolean("active")) { stopSelf(); return START_NOT_STICKY }
    latestState = raw
    val cover = state.optString("cover")
    if (cover != artworkUrl) {
      artworkUrl = cover; artwork = null
      if (cover.startsWith("https://")) artworkWorker.execute {
        var connection: java.net.HttpURLConnection? = null
        val bitmap = try {
          connection = java.net.URL(cover).openConnection() as java.net.HttpURLConnection
          connection!!.connectTimeout = 5000; connection!!.readTimeout = 5000
          connection!!.inputStream.use { input ->
            val output = java.io.ByteArrayOutputStream()
            val buffer = ByteArray(8192)
            while (output.size() <= 2 * 1024 * 1024) {
              val read = input.read(buffer)
              if (read < 0) break
              output.write(buffer, 0, read)
            }
            val bytes = output.toByteArray()
            if (bytes.size > 2 * 1024 * 1024) null else {
              val options = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
              android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
              options.inSampleSize = maxOf(1, maxOf(options.outWidth, options.outHeight) / 512)
              options.inJustDecodeBounds = false
              android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
            }
          }
        } catch (_: Exception) { null } finally { connection?.disconnect() }
        Handler(mainLooper).post {
          if (!destroyed && artworkUrl == cover) {
            artwork = bitmap
            latestState?.let { onStartCommand(Intent(this, SystemMediaService::class.java).putExtra("state", it), 0, 0) }
          }
        }
      }
    }
    val playing = state.optBoolean("playing")
    val title = state.optString("title")
    val artist = state.optString("artist")
    session.setMetadata(MediaMetadata.Builder().putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, artwork).putString(MediaMetadata.METADATA_KEY_TITLE, title).putString(MediaMetadata.METADATA_KEY_ARTIST, artist).putLong(MediaMetadata.METADATA_KEY_DURATION, (state.optDouble("duration", 0.0) * 1000).toLong()).build())
    session.setPlaybackState(PlaybackState.Builder().setActions(PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS or PlaybackState.ACTION_SEEK_TO or PlaybackState.ACTION_STOP).setState(if (playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED, (state.optDouble("position", 0.0) * 1000).toLong(), if (playing) state.optDouble("rate", 1.0).toFloat() else 0f, SystemClock.elapsedRealtime()).build())
    val launch = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    val builder = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, "playback") else Notification.Builder(this)
    val notification = builder.setCategory(Notification.CATEGORY_TRANSPORT).setSmallIcon(android.R.drawable.ic_media_play).setLargeIcon(artwork).setContentTitle(title).setContentText(artist).setContentIntent(launch).setVisibility(Notification.VISIBILITY_PUBLIC).setOnlyAlertOnce(true).setOngoing(playing)
      .addAction(Notification.Action.Builder(android.R.drawable.ic_media_previous, "上一首", action("previoustrack")).build())
      .addAction(Notification.Action.Builder(if (playing) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play, if (playing) "暂停" else "播放", action(if (playing) "pause" else "play")).build())
      .addAction(Notification.Action.Builder(android.R.drawable.ic_media_next, "下一首", action("nexttrack")).build())
      .setStyle(Notification.MediaStyle().setMediaSession(session.sessionToken).setShowActionsInCompactView(0, 1, 2)).build()
    if (playing || foreground) { startForeground(42, notification); foreground = true }
    else getSystemService(NotificationManager::class.java).notify(42, notification)
    if (!playing && foreground) { stopForeground(false); foreground = false }
    return START_NOT_STICKY
  }
  override fun onDestroy() {
    destroyed = true; artworkWorker.shutdownNow()
    session.isActive = false; session.release()
    getSystemService(NotificationManager::class.java).cancel(42)
    super.onDestroy()
  }
}
