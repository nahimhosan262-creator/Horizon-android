package dev.horizon.android;

import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;
import android.os.Bundle;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.concurrent.atomic.AtomicBoolean;

public final class HorizonActivity extends android.app.NativeActivity {
    private static final int REQUEST_IMPORT = 4101;
    private static final int REQUEST_REPORT_FOLDER = 4102;
    private static final String PREFS = "horizon_report_storage";
    private static final String TREE_URI = "tree_uri";
    private static final String PROMPTED = "prompted";
    private static final AtomicBoolean SYNCING = new AtomicBoolean(false);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        com.discord.socialsdk.DiscordSocialSdkInit.setEngineActivity(this);

        getWindow().getDecorView().post(() -> {
            String saved = getSharedPreferences(PREFS, MODE_PRIVATE)
                    .getString(TREE_URI, null);
            if (saved != null) {
                syncReports();
            } else if (!getSharedPreferences(PREFS, MODE_PRIVATE)
                    .getBoolean(PROMPTED, false)) {
                chooseReportFolder();
            }
        });
    }

    private void chooseReportFolder() {
        try {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
            intent.addFlags(
                    Intent.FLAG_GRANT_READ_URI_PERMISSION
                    | Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                    | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION
                    | Intent.FLAG_GRANT_PREFIX_URI_PERMISSION
            );
            startActivityForResult(intent, REQUEST_REPORT_FOLDER);
        } catch (RuntimeException error) {
            getSharedPreferences(PREFS, MODE_PRIVATE).edit()
                    .putBoolean(PROMPTED, true).apply();
        }
    }

    static { System.loadLibrary("horizon_android"); }
    private native void nativeDocumentResult(int request, int result, String uri);

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);

        if (request == REQUEST_IMPORT) {
            nativeDocumentResult(request, result,
                    data == null || data.getData() == null
                            ? null : data.getData().toString());
            return;
        }

        if (request != REQUEST_REPORT_FOLDER) return;

        getSharedPreferences(PREFS, MODE_PRIVATE).edit()
                .putBoolean(PROMPTED, true).apply();

        if (result != RESULT_OK || data == null || data.getData() == null) return;

        Uri tree = data.getData();
        int flags = data.getFlags()
                & (Intent.FLAG_GRANT_READ_URI_PERMISSION
                | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);

        try {
            getContentResolver().takePersistableUriPermission(tree, flags);
            getSharedPreferences(PREFS, MODE_PRIVATE).edit()
                    .putString(TREE_URI, tree.toString()).apply();
            syncReports();
        } catch (RuntimeException error) {
            android.util.Log.e("Horizon", "Could not save report folder permission", error);
        }
    }

    @Override
    protected void onPause() {
        syncReports();
        super.onPause();
    }

    @Override
    protected void onStop() {
        syncReports();
        super.onStop();
    }

    private void syncReports() {
        String saved = getSharedPreferences(PREFS, MODE_PRIVATE)
                .getString(TREE_URI, null);
        if (saved == null || !SYNCING.compareAndSet(false, true)) return;

        new Thread(() -> {
            try {
                copyReports(Uri.parse(saved));
            } catch (Exception error) {
                android.util.Log.w("Horizon", "Report export failed", error);
            } finally {
                SYNCING.set(false);
            }
        }, "Horizon report export").start();
    }

    private void copyReports(Uri tree) throws Exception {
        File source = new File(getFilesDir(), "performance");
        File canonical = source.getCanonicalFile();
        File[] reports = source.listFiles();
        if (reports == null) return;

        String treeId = DocumentsContract.getTreeDocumentId(tree);
        Uri root = DocumentsContract.buildDocumentUriUsingTree(tree, treeId);
        String folderId = findChild(tree, treeId, "Horizon",
                DocumentsContract.Document.MIME_TYPE_DIR);

        if (folderId == null) {
            Uri created = DocumentsContract.createDocument(
                    getContentResolver(), root,
                    DocumentsContract.Document.MIME_TYPE_DIR, "Horizon");
            if (created == null) return;
            folderId = DocumentsContract.getDocumentId(created);
        }

        long total = 0;
        for (File report : reports) {
            if (!report.isFile() || report.getName().endsWith(".partial")) continue;
            if (!report.getCanonicalFile().getParentFile().equals(canonical)) continue;

            long length = report.length();
            if (length <= 0 || length > 4L * 1024 * 1024
                    || total + length > 16L * 1024 * 1024) continue;

            String name = report.getName();
            String documentId = findChild(tree, folderId, name, null);
            Uri destination;

            if (documentId == null) {
                destination = DocumentsContract.createDocument(
                        getContentResolver(),
                        DocumentsContract.buildDocumentUriUsingTree(tree, folderId),
                        "application/octet-stream", name);
            } else {
                destination = DocumentsContract.buildDocumentUriUsingTree(tree, documentId);
            }
            if (destination == null) continue;

            try (InputStream input = new FileInputStream(report);
                 OutputStream output = getContentResolver()
                         .openOutputStream(destination, "wt")) {
                if (output == null) continue;
                byte[] buffer = new byte[16384];
                int count;
                long copied = 0;
                while ((count = input.read(buffer)) != -1) {
                    copied += count;
                    if (copied > 4L * 1024 * 1024) break;
                    output.write(buffer, 0, count);
                }
                total += copied;
            }
        }
    }

    private String findChild(Uri tree, String parentId,
                             String name, String mimeType) {
        Uri children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, parentId);
        String[] columns = {
                DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                DocumentsContract.Document.COLUMN_MIME_TYPE
        };

        try (Cursor cursor = getContentResolver().query(
                children, columns, null, null, null)) {
            if (cursor == null) return null;
            while (cursor.moveToNext()) {
                String childName = cursor.getString(1);
                String childMime = cursor.getString(2);
                if (name.equals(childName)
                        && (mimeType == null || mimeType.equals(childMime))) {
                    return cursor.getString(0);
                }
            }
        } catch (RuntimeException error) {
            android.util.Log.w("Horizon", "Could not inspect report folder", error);
        }
        return null;
    }
}
