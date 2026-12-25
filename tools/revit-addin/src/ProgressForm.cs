using System.Drawing;
using System.Windows.Forms;

namespace CreaBim.RevitExport
{
    /// <summary>A small window showing which family is being exported, with Stop.</summary>
    internal sealed class ProgressForm : Form
    {
        private readonly Label label = new Label();
        private readonly ProgressBar bar = new ProgressBar();
        public bool Stopped { get; private set; }

        public ProgressForm(int total)
        {
            Text = "CreaBIM – export rodín";
            FormBorderStyle = FormBorderStyle.FixedDialog;
            StartPosition = FormStartPosition.CenterScreen;
            MinimizeBox = false;
            MaximizeBox = false;
            ShowInTaskbar = false;
            TopMost = true;
            ClientSize = new Size(520, 110);
            label.SetBounds(12, 10, 496, 36);
            bar.SetBounds(12, 50, 496, 18);
            bar.Maximum = total < 1 ? 1 : total;
            var stop = new Button { Text = "Zastaviť" };
            stop.SetBounds(418, 76, 90, 26);
            stop.Click += (s, e) => { Stopped = true; label.Text = "Zastavujem po tejto rodine…"; };
            Controls.Add(label);
            Controls.Add(bar);
            Controls.Add(stop);
        }

        public void Step(int done, string what)
        {
            label.Text = what;
            bar.Value = System.Math.Min(done, bar.Maximum);
            Refresh();
            Application.DoEvents();
        }
    }
}
