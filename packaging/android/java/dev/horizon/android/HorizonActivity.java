package dev.horizon.android;

public final class HorizonActivity extends android.app.NativeActivity {
    static { System.loadLibrary("horizon_android"); }

    private native void nativeDocumentResult(int request, int result, String uri);
    private native void nativeDiscordOAuthCallback(String uri);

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
        com.discord.socialsdk.DiscordSocialSdkInit.setEngineActivity(this);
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
