package dev.horizon.android;

/** SAF result callback only. The native activity, UI and file operations stay Rust. */
public final class HorizonActivity extends android.app.NativeActivity {
    private native void nativeDocumentResult(int request, int result, String uri);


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

    private boolean gameLoaded = false;
    private java.io.File nativeLibrary;

    private void loadGame() {
        if (gameLoaded) return;
        gameLoaded = true;
        java.io.File selected = NativeMods.chosen(this, versionName());
        if (selected != null) {
            try {
                android.system.Os.setenv("HORIZON_GAME_LIBRARY", selected.getPath(), true);
                System.load(selected.getPath());
                nativeLibrary = selected;
                return;
            } catch (Throwable error) {
                NativeMods.failed(this, error.getClass().getSimpleName());
            }
        }
        try { android.system.Os.unsetenv("HORIZON_GAME_LIBRARY"); }
        catch (android.system.ErrnoException ignored) {}
        System.loadLibrary("horizon_android");
    }

    private String versionName() {
        try {
            String v = getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
            return v == null ? "" : v;
        } catch (android.content.pm.PackageManager.NameNotFoundException e) {
            return "";
        }
    }

    @Override protected void onCreate(android.os.Bundle state) {
        loadGame();
        super.onCreate(state);
    }

    public void firstFrame() {
        NativeMods.started(this);
    }

    @Override protected void onActivityResult(int request, int result, android.content.Intent data) {
        super.onActivityResult(request, result, data);
        if (request != 4101) return;
        nativeDocumentResult(request, result,
                data == null || data.getData() == null ? null : data.getData().toString());
    }
}
