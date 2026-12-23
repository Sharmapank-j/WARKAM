package org.warkam.lab;

import android.app.Activity;
import android.content.res.ColorStateList;
import android.os.Bundle;
import android.util.Log;
import android.view.Gravity;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;

import java.io.BufferedReader;
import java.io.File;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

public final class MainActivity extends Activity {
    private static final String TAG = "WARKAM_LAB";
    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private final List<Button> actionButtons = new ArrayList<>();
    private TextView output;
    private EditText objectiveInput;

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
        labLabel.setText("ANDROID LAB  /  LOCAL EXPERIMENT");
        labLabel.setTextColor(0xFF73CBA0);
        labLabel.setTextSize(11);
        labLabel.setPadding(0, dp(4), 0, dp(28));
        page.addView(labLabel);

        TextView heading = new TextView(this);
        heading.setText("How can I assist?");
        heading.setTextColor(0xFFF4F5F7);
        heading.setTextSize(25);
        page.addView(heading);

        TextView description = new TextView(this);
        description.setText("Intelligence, wherever you are. An experimental offline runtime; no network or elevated permissions.");
        description.setTextColor(0xFFB7BAC2);
        description.setTextSize(14);
        description.setPadding(0, dp(6), 0, dp(18));
        page.addView(description);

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
        inputParams.bottomMargin = dp(8);
        page.addView(objectiveInput, inputParams);

        addAction(page, "Run locally", "run", 0xFFA5BAFF, 0xFF101114);
        addAction(page, "Check runtime status", "status", 0xFF303238, 0xFFF4F5F7);
        addAction(page, "Run 7-scenario demo", "demo", 0xFF303238, 0xFFF4F5F7);

        TextView outputTitle = new TextView(this);
        outputTitle.setText("LOCAL RUNTIME");
        outputTitle.setTextColor(0xFF73CBA0);
        outputTitle.setTextSize(11);
        outputTitle.setPadding(0, dp(18), 0, dp(8));
        page.addView(outputTitle);

        output = new TextView(this);
        output.setTextColor(0xFFF4F5F7);
        output.setTextSize(12);
        output.setTextIsSelectable(true);
        output.setTypeface(Typeface.MONOSPACE);
        output.setPadding(dp(14), dp(14), dp(14), dp(14));
        output.setBackground(roundedBackground(0xFF1B1D22));

        ScrollView scroll = new ScrollView(this);
        scroll.addView(output);
        LinearLayout.LayoutParams scrollParams = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            0,
            1
        );
        page.addView(scroll, scrollParams);

        setContentView(page);
        showOutput("Starting local runtime check...");
        runCommand("status", null);
    }

    private void addAction(LinearLayout page, String label, String action, int background, int foreground) {
        Button button = new Button(this);
        button.setText(label);
        button.setAllCaps(false);
        button.setTextSize(14);
        button.setTextColor(foreground);
        button.setBackgroundTintList(ColorStateList.valueOf(background));
        button.setMinHeight(dp(48));
        button.setOnClickListener(view -> {
            if ("run".equals(action)) {
                String objective = objectiveInput.getText().toString().trim();
                if (objective.isEmpty()) {
                    showOutput("Enter an objective to run it locally.");
                    return;
                }
                runCommand(action, objective);
            } else {
                runCommand(action, null);
            }
        });
        actionButtons.add(button);
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT
        );
        params.bottomMargin = dp(6);
        page.addView(button, params);
    }

    private void runCommand(String action, String objective) {
        setButtonsEnabled(false);
        showOutput("Running " + action + " locally...");

        worker.execute(() -> {
            String result;
            try {
                File cli = locateCliExecutable();
                File dataDirectory = new File(getFilesDir(), "warkam-data");
                File workspaceDirectory = new File(getFilesDir(), "demo-workspace");

                List<String> command = new ArrayList<>();
                command.add(cli.getAbsolutePath());
                command.add("--data-dir");
                command.add(dataDirectory.getAbsolutePath());
                command.add(action);
                if ("demo".equals(action)) {
                    command.add("--workspace");
                    command.add(workspaceDirectory.getAbsolutePath());
                } else if ("run".equals(action)) {
                    command.add("--mode");
                    command.add("offline");
                    command.add("--workspace");
                    command.add(workspaceDirectory.getAbsolutePath());
                    command.add(objective);
                }

                Process process = new ProcessBuilder(command)
                    .redirectErrorStream(true)
                    .start();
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
                setButtonsEnabled(true);
            });
        });
    }

    private File locateCliExecutable() throws Exception {
        File cli = new File(getApplicationInfo().nativeLibraryDir, "libwarkam.so");
        if (!cli.isFile() || !cli.canExecute()) {
            throw new IllegalStateException("Bundled Android ARM64 CLI is unavailable or not executable.");
        }
        return cli;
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
    }

    @Override
    protected void onDestroy() {
        worker.shutdownNow();
        super.onDestroy();
    }
}
