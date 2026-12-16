package dev.horizon.android;

public final class HorizonActivity extends android.app.NativeActivity {
    static { System.loadLibrary("horizon_android"); }

    public static void initializeDiscordActivity(android.app.Activity activity) {
        Runnable initialize = () ->
                com.discord.socialsdk.DiscordSocialSdkInit.setEngineActivity(activity);
        if (android.os.Looper.myLooper() == android.os.Looper.getMainLooper()) {
            initialize.run();
            return;
        }

        java.util.concurrent.CountDownLatch completed = new java.util.concurrent.CountDownLatch(1);
        java.util.concurrent.atomic.AtomicReference<RuntimeException> failure =
                new java.util.concurrent.atomic.AtomicReference<>();
        activity.runOnUiThread(() -> {
            try {
                initialize.run();
            } catch (RuntimeException error) {
                failure.set(error);
            } finally {
                completed.countDown();
            }
        });
        try {
            if (!completed.await(5, java.util.concurrent.TimeUnit.SECONDS)) {
                throw new IllegalStateException("Timed out initializing Discord activity");
            }
        } catch (InterruptedException error) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException("Interrupted initializing Discord activity", error);
        }
        if (failure.get() != null) {
            throw failure.get();
        }
    }

    private native void nativeDocumentResult(int request, int result, String uri);

    @Override
    protected void onActivityResult(int request, int result, android.content.Intent data) {
        super.onActivityResult(request, result, data);
        if (request != 4101) return;
        nativeDocumentResult(request, result,
                data == null || data.getData() == null ? null : data.getData().toString());
    }
}
