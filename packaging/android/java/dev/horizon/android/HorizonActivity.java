package dev.horizon.android;

public final class HorizonActivity extends android.app.NativeActivity {
    static { System.loadLibrary("horizon_android"); }

    private native void nativeDocumentResult(int request, int result, String uri);
    private native void nativeDiscordOAuthCallback(String uri);

    public void startMinecraftDownloadService() {
        if (android.os.Build.VERSION.SDK_INT >= 33
                && checkSelfPermission("android.permission.POST_NOTIFICATIONS")
                    != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{"android.permission.POST_NOTIFICATIONS"}, 2631);
        }
        android.content.Intent service = new android.content.Intent(this, MinecraftDownloadService.class);
        if (android.os.Build.VERSION.SDK_INT >= 26) startForegroundService(service);
        else startService(service);
    }

    public void updateMinecraftDownloadNotification(String title, String detail,
                                                     int progress, int max, boolean indeterminate) {
        MinecraftDownloadService.update(this, title, detail, progress, max, indeterminate);
    }

    public void finishMinecraftDownloadNotification(boolean success, String detail) {
        MinecraftDownloadService.finish(this, success, detail);
    }

    public void stopMinecraftDownloadService() {
        stopService(new android.content.Intent(this, MinecraftDownloadService.class));
    }

    private void handleDiscordIntent(android.content.Intent intent) {
        if (intent == null || intent.getData() == null) return;

        String uri = intent.getData().toString();
        if (uri.startsWith("discord-1575461003578052648:/authorize/callback")) {
            nativeDiscordOAuthCallback(uri);
        }
    }

    @Override
    protected void onCreate(android.os.Bundle state) {
        super.onCreate(state);
        // Discord SDK init disabled for crash test
        handleDiscordIntent(getIntent());
    }

    @Override
    protected void onNewIntent(android.content.Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleDiscordIntent(intent);
    }

    @Override
    protected void onActivityResult(int request, int result, android.content.Intent data) {
        super.onActivityResult(request, result, data);
        if (request != 4101) return;
        nativeDocumentResult(request, result,
                data == null || data.getData() == null ? null : data.getData().toString());
    }
}
