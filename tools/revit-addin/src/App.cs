using System.Reflection;
using Autodesk.Revit.Attributes;
using Autodesk.Revit.DB;
using Autodesk.Revit.UI;

namespace CreaBim.RevitExport
{
    /// <summary>
    /// The add-in: a tab "CreaBIM" with one button, "Export rodín pre
    /// CreaBIM", usable with no project open.
    /// </summary>
    public class App : IExternalApplication
    {
        public const string TabName = "CreaBIM";

        public Result OnStartup(UIControlledApplication a)
        {
            try
            {
                a.CreateRibbonTab(TabName);
            }
            catch (Autodesk.Revit.Exceptions.ArgumentException)
            {
                // the tab is there already
            }
            RibbonPanel panel = a.CreateRibbonPanel(TabName, "Knižnica prvkov");
            var button = new PushButtonData(
                "CreaBimExportFamilies",
                "Export rodín\npre CreaBIM",
                Assembly.GetExecutingAssembly().Location,
                typeof(ExportCommand).FullName)
            {
                ToolTip = "Prevedie všetky rodiny (.rfa) zvoleného priečinka na súbory knižnice prvkov CreaBIM: "
                    + "tvar každého typu s materiálmi, parametre, pripojenia potrubí a výrobcu.",
                LongDescription = "Súbory sa zapíšu do %APPDATA%\\CreaBIM\\revit-export. V CreaBIM ich pridáte cez "
                    + "Správa › Knižnica prvkov › Pridať objekty z Revit rodín…",
                AvailabilityClassName = typeof(Always).FullName,
            };
            panel.AddItem(button);
            return Result.Succeeded;
        }

        public Result OnShutdown(UIControlledApplication a) => Result.Succeeded;
    }

    /// <summary>The button works with no project or family open too.</summary>
    public class Always : IExternalCommandAvailability
    {
        public bool IsCommandAvailable(UIApplication app, CategorySet selected) => true;
    }
}
