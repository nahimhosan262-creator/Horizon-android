package dev.horizon.android;

public final class MinecraftDownloadService extends android.app.Service {
    private static final int NOTIFICATION_ID = 2630;
    private static final String CHANNEL_ID = "minecraft_downloads";
    private static volatile MinecraftDownloadService instance;

    @Override public void onCreate() {
        super.onCreate();
        instance = this;
        android.app.NotificationManager manager = getSystemService(android.app.NotificationManager.class);
        if (android.os.Build.VERSION.SDK_INT >= 26) {
            manager.createNotificationChannel(new android.app.NotificationChannel(
                CHANNEL_ID, "Minecraft downloads", android.app.NotificationManager.IMPORTANCE_LOW));
        }
        startForeground(NOTIFICATION_ID, build("Downloading Minecraft", "Preparing download…", 0, 0, true));
    }

    @Override public int onStartCommand(android.content.Intent intent, int flags, int startId) {
        return START_NOT_STICKY;
    }

    static void update(android.content.Context context, String title, String detail,
                       int progress, int max, boolean indeterminate) {
        android.app.Notification notification = build(context, title, detail, progress, max, indeterminate);
        android.app.NotificationManager manager =
            context.getSystemService(android.app.NotificationManager.class);
        manager.notify(NOTIFICATION_ID, notification);
    }

    static void finish(android.content.Context context, boolean success, String detail) {
        android.app.NotificationManager manager =
            context.getSystemService(android.app.NotificationManager.class);
        String title = success ? "Minecraft download complete" : "Minecraft download failed";
        android.app.Notification.Builder builder = android.os.Build.VERSION.SDK_INT >= 26
            ? new android.app.Notification.Builder(context, CHANNEL_ID)
            : new android.app.Notification.Builder(context);
        builder.setSmallIcon(success ? android.R.drawable.stat_sys_download_done
                                     : android.R.drawable.stat_notify_error)
            .setContentTitle(title)
            .setContentText(detail)
            .setAutoCancel(true)
            .setOnlyAlertOnce(true);
        manager.notify(NOTIFICATION_ID, builder.build());
        context.stopService(new android.content.Intent(context, MinecraftDownloadService.class));
    }

    private static android.app.Notification build(String title, String detail,
                                                   int progress, int max, boolean indeterminate) {
        return build(instance, title, detail, progress, max, indeterminate);
    }

    private static android.app.Notification build(android.content.Context context, String title,
                                                   String detail, int progress, int max, boolean indeterminate) {
        android.app.Notification.Builder builder = android.os.Build.VERSION.SDK_INT >= 26
            ? new android.app.Notification.Builder(context, CHANNEL_ID)
            : new android.app.Notification.Builder(context);
        builder.setSmallIcon(android.R.drawable.stat_sys_download)
            .setContentTitle(title)
            .setContentText(detail)
            .setOnlyAlertOnce(true)
            .setOngoing(true)
            .setCategory(android.app.Notification.CATEGORY_PROGRESS)
            .setProgress(max, progress, indeterminate);
        return builder.build();
    }

    @Override public void onDestroy() {
        instance = null;
        super.onDestroy();
    }

    @Override public android.os.IBinder onBind(android.content.Intent intent) { return null; }
}
