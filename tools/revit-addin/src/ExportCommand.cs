using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using Autodesk.Revit.Attributes;
using Autodesk.Revit.DB;
using Autodesk.Revit.UI;
using Autodesk.Revit.UI.Events;

namespace CreaBim.RevitExport
{
    /// <summary>
    /// "Export rodín pre CreaBIM": every family (.rfa) of a chosen folder and
    /// its sub-folders into %APPDATA%\CreaBIM\revit-export, one file per
    /// family, read by CreaBIM's element library.
    /// </summary>
    [Transaction(TransactionMode.Manual)]
    [Regeneration(RegenerationOption.Manual)]
    public class ExportCommand : IExternalCommand
    {
        /// <summary>Where the files go: CreaBIM's settings folder.</summary>
        public static string OutDir =>
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "CreaBIM", "revit-export");

        private static string LastFolderFile => Path.Combine(OutDir, "posledny-priecinok.txt");

        /// <summary>Revit's backups (`name.0001.rfa`) are not families to export.</summary>
        private static readonly Regex Backup = new Regex(@"\.\d{4}\.rfa$", RegexOptions.IgnoreCase);

        public Result Execute(ExternalCommandData data, ref string message, ElementSet elements)
        {
            UIApplication ui = data.Application;
            Directory.CreateDirectory(OutDir);
            string folder = PickFolder();
            if (folder == null) return Result.Cancelled;
            List<string> files = Directory.EnumerateFiles(folder, "*.rfa", SearchOption.AllDirectories)
                .Where(f => !Backup.IsMatch(f)).OrderBy(f => f, StringComparer.CurrentCultureIgnoreCase).ToList();
            if (files.Count == 0)
            {
                TaskDialog.Show("CreaBIM", "V priečinku " + folder + " nie je žiadna rodina (.rfa).");
                return Result.Cancelled;
            }

            var log = new StringBuilder();
            log.AppendLine($"=== {DateTime.Now:yyyy-MM-dd HH:mm:ss} Revit {ui.Application.VersionNumber}, priečinok {folder}, {files.Count} rodín");
            int done = 0, types = 0, failedFiles = 0, failedTypes = 0;
            var written = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            var progress = new ProgressForm(files.Count);
            EventHandler<DialogBoxShowingEventArgs> dialogs = (s, e) =>
            {
                // a dialog of the scratch project must not stop the run
                log.AppendLine("  dialóg Revitu zatvorený: " + e.DialogId);
                e.OverrideResult(e is TaskDialogShowingEventArgs ? (int)TaskDialogResult.Close : 1);
            };
            ui.DialogBoxShowing += dialogs;
            progress.Show();
            try
            {
                using (var exporter = new Exporter(ui.Application))
                {
                    exporter.Setup();
                    foreach (string f in files)
                    {
                        if (progress.Stopped) break;
                        progress.Step(done, $"{done + 1}/{files.Count}: {Path.GetFileName(f)}");
                        try
                        {
                            Exporter.Result r = exporter.Export(f);
                            string name = Safe(Path.GetFileNameWithoutExtension(f));
                            string outFile = Path.Combine(OutDir, name + ".creabim-revit.json");
                            if (!written.Add(outFile))
                            {
                                outFile = Path.Combine(OutDir, $"{name}-{Math.Abs(f.GetHashCode()):x8}.creabim-revit.json");
                                written.Add(outFile);
                            }
                            File.WriteAllText(outFile, r.Json, new UTF8Encoding(false));
                            types += r.Types;
                            failedTypes += r.Failed;
                            log.AppendLine($"OK  {f}: {r.Types} typov → {Path.GetFileName(outFile)}");
                            foreach (string n in r.Notes) log.AppendLine("    " + n);
                        }
                        catch (Exception e)
                        {
                            failedFiles++;
                            log.AppendLine($"CHYBA {f}: {e.Message}");
                        }
                        done++;
                    }
                }
            }
            finally
            {
                ui.DialogBoxShowing -= dialogs;
                progress.Close();
                File.AppendAllText(Path.Combine(OutDir, "export-log.txt"), log.ToString(), new UTF8Encoding(false));
            }

            var td = new TaskDialog("CreaBIM – export rodín")
            {
                MainInstruction = $"Prevedených rodín: {done - failedFiles} z {files.Count}, typov: {types}",
                MainContent = (failedFiles + failedTypes > 0
                        ? $"Nepodarilo sa: rodín {failedFiles}, typov {failedTypes} (dôvody v export-log.txt).\n\n"
                        : "")
                    + "Súbory sú v " + OutDir + ".\n\nV CreaBIM: Správa › Knižnica prvkov › Pridať objekty z Revit rodín…",
            };
            td.AddCommandLink(TaskDialogCommandLinkId.CommandLink1, "Otvoriť priečinok");
            td.CommonButtons = TaskDialogCommonButtons.Close;
            if (td.Show() == TaskDialogResult.CommandLink1)
            {
                System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("explorer.exe", "\"" + OutDir + "\"") { UseShellExecute = true });
            }
            return Result.Succeeded;
        }

        private static string PickFolder()
        {
            string last = null;
            try { if (File.Exists(LastFolderFile)) last = File.ReadAllText(LastFolderFile).Trim(); } catch (Exception) { }
            using (var d = new System.Windows.Forms.FolderBrowserDialog
            {
                Description = "Priečinok s rodinami Revitu (.rfa), aj s podpriečinkami",
                ShowNewFolderButton = false,
            })
            {
                if (!string.IsNullOrEmpty(last) && Directory.Exists(last)) d.SelectedPath = last;
                if (d.ShowDialog() != System.Windows.Forms.DialogResult.OK) return null;
                try { File.WriteAllText(LastFolderFile, d.SelectedPath); } catch (Exception) { }
                return d.SelectedPath;
            }
        }

        private static string Safe(string name)
        {
            var bad = Path.GetInvalidFileNameChars();
            return new string(name.Select(c => bad.Contains(c) ? '_' : c).ToArray());
        }
    }
}
