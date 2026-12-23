package org.warkam.lab;

import android.app.Activity;
import android.app.ActivityManager;
import android.content.res.ColorStateList;
import android.os.Bundle;
import android.os.Environment;
import android.os.StatFs;
import android.util.Log;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Spinner;
import android.widget.TextView;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

public final class MainActivity extends Activity {
    private static final String TAG = "WARKAM_LAB";
    private static final String MODEL_REPOSITORY = "https://huggingface.co/bartowski/Qwen2.5-0.5B-Instruct-GGUF/resolve/";
    private static final ModelChoice[] MODELS = {
        new ModelChoice("Qwen2.5 0.5B Instruct · Q4_K_M", "Qwen2.5-0.5B-Instruct-Q4_K_M.gguf", "21ef23001f314d0895bd8439b08157c2d4cd9bb7", 397_808_192L, "6eb923e7d26e9cea28811e1a8e852009b21242fb157b26149d3b188f3a8c8653"),
        new ModelChoice("Qwen2.5 0.5B Instruct · Q5_K_M", "Qwen2.5-0.5B-Instruct-Q5_K_M.gguf", "19a87373cfb4aa963a46c57badb75f67082771c7", 420_086_336L, "a0a413dcbb4676f21d4c951b98a393324694edb1a20a4f9547d1de8d2919ff3b"),
        new ModelChoice("Qwen2.5 0.5B Instruct · Q8_0", "Qwen2.5-0.5B-Instruct-Q8_0.gguf", "9a019c5233eea20db2c2cd48f9680fb0408e962d", 531_068_480L, "25130a98aa782284a7dabea0c23245b2fd371ed47244e79d78b8ec23245fdf96")
    };

    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private final List<Button> actionButtons = new ArrayList<>();
    private TextView output;
    private TextView capacity;
    private TextView modelStatus;
    private EditText objectiveInput;
    private Spinner modelPicker;
    private Button downloadButton;
    private Button inferenceButton;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setPadding(dp(24), dp(28), dp(24), dp(20));
        page.setBackgroundColor(0xFF101114);

        TextView title = new TextView(this);
        title.setText("warkam.");
        title.setTextColor(0xFFF4F5F7);
        title.setTextSize(30);
        title.setGravity(Gravity.START);
        page.addView(title);

        TextView labLabel = new TextView(this);
        labLabel.setText("ANDROID LAB  /  ON-DEVICE INFERENCE");
        labLabel.setTextColor(0xFF73CBA0);
        labLabel.setTextSize(11);
        labLabel.setPadding(0, dp(4), 0, dp(20));
        page.addView(labLabel);

        TextView heading = new TextView(this);
        heading.setText("How can I assist?");
        heading.setTextColor(0xFFF4F5F7);
        heading.setTextSize(25);
        page.addView(heading);

        TextView description = new TextView(this);
        description.setText("Choose a local model, review device capacity, and run inference without a cloud provider.");
        description.setTextColor(0xFFB7BAC2);
        description.setTextSize(14);
        description.setPadding(0, dp(6), 0, dp(16));
        page.addView(description);

        TextView capacityTitle = sectionTitle("DEVICE CAPACITY");
        capacityTitle.setPadding(0, 0, 0, dp(6));
        page.addView(capacityTitle);

        capacity = new TextView(this);
        capacity.setTextColor(0xFFF4F5F7);
        capacity.setTextSize(13);
        capacity.setPadding(dp(14), dp(12), dp(14), dp(12));
        capacity.setBackground(roundedBackground(0xFF1B1D22));
        page.addView(capacity);

        TextView modelTitle = sectionTitle("LOCAL MODEL");
        modelTitle.setPadding(0, dp(18), 0, dp(6));
        page.addView(modelTitle);

        modelPicker = new Spinner(this);
        modelPicker.setBackground(roundedBackground(0xFF1B1D22));
        ArrayAdapter<ModelChoice> modelAdapter = new ArrayAdapter<ModelChoice>(
            this,
            android.R.layout.simple_spinner_item,
            MODELS
        ) {
            @Override
            public View getView(int position, View convertView, ViewGroup parent) {
                TextView view = (TextView) super.getView(position, convertView, parent);
                view.setTextColor(0xFFF4F5F7);
                view.setPadding(dp(12), dp(8), dp(12), dp(8));
                return view;
            }

            @Override
            public View getDropDownView(int position, View convertView, ViewGroup parent) {
                TextView view = (TextView) super.getDropDownView(position, convertView, parent);
                view.setTextColor(0xFFF4F5F7);
                view.setBackgroundColor(0xFF1B1D22);
                view.setPadding(dp(12), dp(12), dp(12), dp(12));
                return view;
            }
        };
        modelAdapter.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        modelPicker.setAdapter(modelAdapter);
        modelPicker.setSelection(getPreferences(MODE_PRIVATE).getInt("selected_model", 0));
        modelPicker.setOnItemSelectedListener(new android.widget.AdapterView.OnItemSelectedListener() {
            @Override
            public void onItemSelected(android.widget.AdapterView<?> parent, View view, int position, long id) {
                getPreferences(MODE_PRIVATE).edit().putInt("selected_model", position).apply();
                updateModelInfo();
            }

            @Override
            public void onNothingSelected(android.widget.AdapterView<?> parent) {
                updateModelInfo();
            }
        });
        page.addView(modelPicker, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT
        ));

        modelStatus = new TextView(this);
        modelStatus.setTextColor(0xFFB7BAC2);
        modelStatus.setTextSize(12);
        modelStatus.setPadding(dp(2), dp(6), dp(2), dp(2));
        page.addView(modelStatus);

        objectiveInput = new EditText(this);
        objectiveInput.setSingleLine(false);
        objectiveInput.setMinLines(2);
        objectiveInput.setMaxLines(4);
        objectiveInput.setGravity(Gravity.TOP | Gravity.START);
        objectiveInput.setTextSize(15);
        objectiveInput.setTextColor(0xFFF4F5F7);
        objectiveInput.setHintTextColor(0xFF9A9DA6);
        objectiveInput.setHint("Ask or accomplish anything...");
        objectiveInput.setPadding(dp(14), dp(12), dp(14), dp(12));
        objectiveInput.setBackground(roundedBackground(0xFF1B1D22));
        LinearLayout.LayoutParams inputParams = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT
        );
        inputParams.topMargin = dp(14);
        inputParams.bottomMargin = dp(8);
        page.addView(objectiveInput, inputParams);

        downloadButton = addAction(page, "Download selected model", 0xFF303238, 0xFFF4F5F7, this::downloadSelectedModel);
        inferenceButton = addAction(page, "Run with selected model", 0xFFA5BAFF, 0xFF101114, this::runSelectedModel);
        addAction(page, "Run locally (offline harness)", 0xFF303238, 0xFFF4F5F7, this::runOfflineObjective);
        addAction(page, "Check runtime status", 0xFF303238, 0xFFF4F5F7, () -> runCommand("status", null, false));
        addAction(page, "Run 7-scenario demo", 0xFF303238, 0xFFF4F5F7, () -> runCommand("demo", null, false));

        TextView outputTitle = sectionTitle("LOCAL RUNTIME");
        outputTitle.setPadding(0, dp(18), 0, dp(8));
        page.addView(outputTitle);

        output = new TextView(this);
        output.setTextColor(0xFFF4F5F7);
        output.setTextSize(12);
        output.setTextIsSelectable(true);
        output.setTypeface(Typeface.MONOSPACE);
        output.setMinHeight(dp(140));
        output.setPadding(dp(14), dp(14), dp(14), dp(14));
        output.setBackground(roundedBackground(0xFF1B1D22));
        page.addView(output);

        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.addView(page);
        setContentView(scroll);
        updateCapacity();
        updateModelInfo();
        showOutput("Starting local runtime check...");
        runCommand("status", null, false);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (modelStatus != null) {
            updateCapacity();
            updateModelInfo();
        }
    }

    private TextView sectionTitle(String value) {
        TextView title = new TextView(this);
        title.setText(value);
        title.setTextColor(0xFF73CBA0);
        title.setTextSize(11);
        return title;
    }

    private Button addAction(LinearLayout page, String label, int background, int foreground, Runnable action) {
        Button button = new Button(this);
        button.setText(label);
        button.setAllCaps(false);
        button.setTextSize(14);
        button.setTextColor(foreground);
        button.setBackgroundTintList(ColorStateList.valueOf(background));
        button.setMinHeight(dp(48));
        button.setOnClickListener(view -> action.run());
        actionButtons.add(button);
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT
        );
        params.topMargin = dp(6);
        page.addView(button, params);
        return button;
    }

    private void runOfflineObjective() {
        String objective = objectiveInput.getText().toString().trim();
        if (objective.isEmpty()) {
            showOutput("Enter an objective to run it locally.");
            return;
        }
        runCommand("run", objective, false);
    }

    private void runSelectedModel() {
        String objective = objectiveInput.getText().toString().trim();
        if (objective.isEmpty()) {
            showOutput("Enter an objective to run it with the selected model.");
            return;
        }
        runCommand("run", objective, true);
    }

    private void downloadSelectedModel() {
        ModelChoice model = selectedModel();
        setButtonsEnabled(false);
        showOutput("Downloading " + model.label + " over HTTPS. This model is " + formatBytes(model.size) + ".");
        worker.execute(() -> {
            String result;
            try {
                File modelsDirectory = new File(getFilesDir(), "models");
                if (!modelsDirectory.isDirectory() && !modelsDirectory.mkdirs()) {
                    throw new IllegalStateException("Could not create the private model directory.");
                }
                File destination = new File(modelsDirectory, model.fileName);
                File partial = new File(modelsDirectory, model.fileName + ".part");
                downloadAndVerify(model, partial, destination);
                result = "Model downloaded and SHA-256 verified.\n\n"
                    + model.label + "\n"
                    + "File size: " + formatBytes(destination.length()) + "\n"
                    + "Stored in app-private storage. Inference memory use will be higher than file size.";
                Log.i(TAG, "Downloaded and verified " + model.fileName);
            } catch (Exception exception) {
                result = "Model download failed:\n" + exception;
                Log.e(TAG, "Model download failed", exception);
            }
            String finalResult = result;
            runOnUiThread(() -> {
                showOutput(finalResult);
                updateCapacity();
                updateModelInfo();
                setButtonsEnabled(true);
            });
        });
    }

    private void downloadAndVerify(ModelChoice model, File partial, File destination) throws Exception {
        HttpURLConnection connection = null;
        try {
            URL url = new URL(MODEL_REPOSITORY + model.revision + "/" + model.fileName + "?download=true");
            if (!"https".equalsIgnoreCase(url.getProtocol())) {
                throw new IllegalArgumentException("Model downloads must use HTTPS.");
            }
            connection = (HttpURLConnection) url.openConnection();
            connection.setInstanceFollowRedirects(true);
            connection.setConnectTimeout(20_000);
            connection.setReadTimeout(60_000);
            connection.setRequestProperty("User-Agent", "WARKAM-Lab-Android/0.1.1");
            connection.connect();
            if (connection.getResponseCode() < 200 || connection.getResponseCode() >= 300
                || !"https".equalsIgnoreCase(connection.getURL().getProtocol())) {
                throw new IllegalStateException("Model host returned HTTP " + connection.getResponseCode()
                    + " or redirected away from HTTPS.");
            }

            MessageDigest digest = MessageDigest.getInstance("SHA-256");
            long totalBytes = 0;
            long lastProgressBytes = 0;
            try (InputStream input = connection.getInputStream();
                 FileOutputStream fileOutput = new FileOutputStream(partial)) {
                byte[] buffer = new byte[64 * 1024];
                int read;
                while ((read = input.read(buffer)) != -1) {
                    totalBytes += read;
                    if (totalBytes > model.size) {
                        throw new IllegalStateException("Downloaded model exceeded its pinned size.");
                    }
                    digest.update(buffer, 0, read);
                    fileOutput.write(buffer, 0, read);
                    if (totalBytes - lastProgressBytes >= 8 * 1024 * 1024) {
                        lastProgressBytes = totalBytes;
                        int percent = (int) (totalBytes * 100 / model.size);
                        long progressBytes = totalBytes;
                        runOnUiThread(() -> showOutput("Downloading " + model.label + "… " + percent + "%\n"
                            + formatBytes(progressBytes) + " / " + formatBytes(model.size)));
                    }
                }
                fileOutput.getFD().sync();
            }

            if (totalBytes != model.size) {
                throw new IllegalStateException("Model size mismatch: expected " + model.size + " bytes, got " + totalBytes + ".");
            }
            String actualHash = toHex(digest.digest());
            if (!model.sha256.equals(actualHash)) {
                throw new IllegalStateException("Model SHA-256 mismatch; the downloaded file was rejected.");
            }
            if (destination.exists() && !destination.delete()) {
                throw new IllegalStateException("Could not replace the previous model file.");
            }
            if (!partial.renameTo(destination)) {
                throw new IllegalStateException("Could not finalize the verified model file.");
            }
        } catch (Exception exception) {
            if (partial.exists() && !partial.delete()) {
                Log.w(TAG, "Could not remove incomplete model download " + partial.getName());
            }
            throw exception;
        } finally {
            if (connection != null) {
                connection.disconnect();
            }
        }
    }

    private void runCommand(String action, String objective, boolean useSelectedModel) {
        ModelChoice requestedModel = useSelectedModel ? selectedModel() : null;
        setButtonsEnabled(false);
        showOutput("Running " + action + (useSelectedModel ? " with the selected on-device model..." : " locally..."));

        worker.execute(() -> {
            String result;
            try {
                File cli = locateCliExecutable("libwarkam.so");
                File dataDirectory = new File(getFilesDir(), "warkam-data");
                File workspaceDirectory = new File(getFilesDir(), "demo-workspace");
                List<String> command = new ArrayList<>();
                command.add(cli.getAbsolutePath());
                command.add("--data-dir");
                command.add(dataDirectory.getAbsolutePath());
                command.add(action);
                File modelFile = null;
                File pocketNpu = null;

                if ("demo".equals(action)) {
                    command.add("--workspace");
                    command.add(workspaceDirectory.getAbsolutePath());
                } else if ("run".equals(action)) {
                    command.add("--mode");
                    command.add(useSelectedModel ? "auto_adaptive" : "offline");
                    command.add("--workspace");
                    command.add(workspaceDirectory.getAbsolutePath());
                    if (useSelectedModel) {
                        modelFile = modelFile(requestedModel);
                        if (!modelFile.isFile() || modelFile.length() != requestedModel.size) {
                            throw new IllegalStateException("Download the selected model before running inference.");
                        }
                        String actualHash = sha256(modelFile);
                        if (!requestedModel.sha256.equals(actualHash)) {
                            throw new IllegalStateException("Selected model SHA-256 does not match; download it again.");
                        }
                        pocketNpu = locateCliExecutable("libpocketnpu.so");
                        command.add("--provider");
                        command.add("pocketnpu");
                    }
                    command.add(objective);
                }

                ProcessBuilder processBuilder = new ProcessBuilder(command).redirectErrorStream(true);
                if (modelFile != null && pocketNpu != null) {
                    processBuilder.environment().put("WARKAM_POCKETNPU_BIN", pocketNpu.getAbsolutePath());
                    processBuilder.environment().put("WARKAM_POCKETNPU_MODEL", modelFile.getAbsolutePath());
                }
                Process process = processBuilder.start();
                StringBuilder captured = new StringBuilder();
                try (BufferedReader reader = new BufferedReader(
                    new InputStreamReader(process.getInputStream(), StandardCharsets.UTF_8))) {
                    String line;
                    while ((line = reader.readLine()) != null) {
                        captured.append(line).append('\n');
                    }
                }

                int exitCode = process.waitFor();
                result = "Exit code: " + exitCode + "\n\n" + captured;
                Log.i(TAG, action + " completed with exit code " + exitCode);
            } catch (Exception exception) {
                result = "Could not run the local CLI:\n" + exception;
                Log.e(TAG, action + " failed", exception);
            }

            String finalResult = result;
            runOnUiThread(() -> {
                showOutput(finalResult);
                updateModelInfo();
                setButtonsEnabled(true);
            });
        });
    }

    private File locateCliExecutable(String name) throws Exception {
        File cli = new File(getApplicationInfo().nativeLibraryDir, name);
        if (!cli.isFile() || !cli.canExecute()) {
            throw new IllegalStateException("Bundled Android ARM64 executable is unavailable: " + name);
        }
        return cli;
    }

    private ModelChoice selectedModel() {
        int position = modelPicker == null ? 0 : modelPicker.getSelectedItemPosition();
        return MODELS[Math.max(0, Math.min(position, MODELS.length - 1))];
    }

    private File modelFile(ModelChoice model) {
        return new File(new File(getFilesDir(), "models"), model.fileName);
    }

    private void updateModelInfo() {
        if (modelStatus == null || modelPicker == null) {
            return;
        }
        ModelChoice model = selectedModel();
        File file = modelFile(model);
        boolean installed = file.isFile() && file.length() == model.size;
        modelStatus.setText("File: " + formatBytes(model.size) + "  ·  "
            + (installed ? "Downloaded; checksum is checked before inference" : "Not downloaded")
            + "\nApache-2.0 model · pinned revision · local inference only");
        downloadButton.setText(installed ? "Download selected model again" : "Download selected model · " + formatBytes(model.size));
        inferenceButton.setEnabled(installed);
    }

    private void updateCapacity() {
        ActivityManager manager = (ActivityManager) getSystemService(ACTIVITY_SERVICE);
        ActivityManager.MemoryInfo memory = new ActivityManager.MemoryInfo();
        manager.getMemoryInfo(memory);
        StatFs storageStats = new StatFs(Environment.getDataDirectory().getPath());
        long freeStorage = storageStats.getAvailableBytes();
        capacity.setText("Available RAM  " + formatBytes(memory.availMem) + " / " + formatBytes(memory.totalMem)
            + "\nFree device storage  " + formatBytes(freeStorage)
            + "\nModel file size is not a runtime-memory estimate.");
    }

    private String sha256(File file) throws Exception {
        MessageDigest digest = MessageDigest.getInstance("SHA-256");
        try (InputStream input = new FileInputStream(file)) {
            byte[] buffer = new byte[64 * 1024];
            int read;
            while ((read = input.read(buffer)) != -1) {
                digest.update(buffer, 0, read);
            }
        }
        return toHex(digest.digest());
    }

    private String toHex(byte[] bytes) {
        StringBuilder value = new StringBuilder(bytes.length * 2);
        for (byte item : bytes) {
            value.append(String.format(Locale.ROOT, "%02x", item & 0xff));
        }
        return value.toString();
    }

    private String formatBytes(long bytes) {
        return String.format(Locale.US, "%.2f GiB", bytes / (1024d * 1024d * 1024d));
    }

    private void showOutput(String text) {
        output.setText(text);
    }

    private GradientDrawable roundedBackground(int color) {
        GradientDrawable background = new GradientDrawable();
        background.setColor(color);
        background.setCornerRadius(dp(12));
        return background;
    }

    private int dp(float value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private void setButtonsEnabled(boolean enabled) {
        for (Button button : actionButtons) {
            button.setEnabled(enabled);
        }
        if (enabled) {
            updateModelInfo();
        }
    }

    private static final class ModelChoice {
        private final String label;
        private final String fileName;
        private final String revision;
        private final long size;
        private final String sha256;

        private ModelChoice(String label, String fileName, String revision, long size, String sha256) {
            this.label = label;
            this.fileName = fileName;
            this.revision = revision;
            this.size = size;
            this.sha256 = sha256;
        }

        @Override
        public String toString() {
            return label;
        }
    }

    @Override
    protected void onDestroy() {
        worker.shutdownNow();
        super.onDestroy();
    }
}
