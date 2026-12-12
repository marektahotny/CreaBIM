using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using Autodesk.Revit.ApplicationServices;
using Autodesk.Revit.DB;
using Autodesk.Revit.DB.Structure;

namespace CreaBim.RevitExport
{
    /// <summary>
    /// Exports Revit families into the files CreaBIM's element library reads
    /// (format "creabim-revit-family", version 1, described in README.md).
    ///
    /// Each family is loaded into a scratch project (never saved) and one
    /// instance of every type is placed, so Revit itself works out each
    /// type's shape: its parameters, formulas, visibility and voids. The
    /// shape is written in CreaBIM's object axes, in metres: x to the right
    /// seen from the front, the front towards −y, z up from the level. A
    /// family hosted by a wall stands with its back on the wall's room face
    /// at y = 0; one hosted by a ceiling hangs under it (the file gives the
    /// ceiling's height).
    /// </summary>
    internal sealed class Exporter : IDisposable
    {
        public const string Format = "creabim-revit-family";
        public const int Version = 1;
        /// <summary>The most types exported of one family (type catalogues can hold thousands).</summary>
        public const int MaxTypes = 400;
        /// <summary>Triangles of one type above which it is triangulated coarser.</summary>
        public const int CoarseAbove = 150_000;
        private const double Ft = 0.3048;

        private static double M(double metres) => metres / Ft;

        private readonly Application app;
        private Document doc;
        private Level level;
        private double lz;
        private Wall wall;
        private Reference wallFace;
        private double wallFaceY;
        private Floor floor;
        private Ceiling ceiling;
        private Reference ceilingFace;
        private double ceilingZ;
        private readonly List<string> setupNotes = new List<string>();

        private static readonly XYZ WallAt = new XYZ(0, 0, 0);
        private static readonly XYZ FloorAt = new XYZ(M(30), 0, 0);
        private static readonly XYZ CeilingAt = new XYZ(M(50), 0, 0);

        public Exporter(Application app)
        {
            this.app = app;
        }

        public void Dispose()
        {
            if (doc != null && doc.IsValidObject)
            {
                doc.Close(false);
            }
            doc = null;
        }

        /// <summary>
        /// The scratch project: the default project template when there is one
        /// (it has wall, floor and ceiling types), a level, and a wall, a floor
        /// and a ceiling to host families that need them.
        /// </summary>
        public void Setup()
        {
            string template = app.DefaultProjectTemplate;
            doc = !string.IsNullOrEmpty(template) && File.Exists(template)
                ? app.NewProjectDocument(template)
                : app.NewProjectDocument(UnitSystem.Metric);
            using (var tx = new Transaction(doc, "CreaBIM: hostitelia"))
            {
                tx.Start();
                Quiet(tx);
                level = new FilteredElementCollector(doc).OfClass(typeof(Level)).Cast<Level>()
                    .OrderBy(l => Math.Abs(l.Elevation)).FirstOrDefault() ?? Level.Create(doc, 0);
                lz = level.Elevation;
                try
                {
                    ElementId wt = DefaultType(ElementTypeGroup.WallType, typeof(WallType));
                    wall = Wall.Create(doc, Line.CreateBound(new XYZ(M(-10), 0, lz), new XYZ(M(10), 0, lz)),
                        wt, level.Id, M(3.0), 0, false, false);
                }
                catch (Exception e) { setupNotes.Add("stena pre rodiny na stenu: " + e.Message); }
                try
                {
                    ElementId ft = DefaultType(ElementTypeGroup.FloorType, typeof(FloorType));
                    floor = Floor.Create(doc, new List<CurveLoop> { Square(FloorAt, M(10), lz) }, ft, level.Id);
                }
                catch (Exception e) { setupNotes.Add("podlaha pre rodiny na podlahu: " + e.Message); }
                try
                {
                    ElementId ct = DefaultType(ElementTypeGroup.CeilingType, typeof(CeilingType));
                    ceiling = Ceiling.Create(doc, new List<CurveLoop> { Square(CeilingAt, M(10), lz) }, ct, level.Id);
                    ceiling.get_Parameter(BuiltInParameter.CEILING_HEIGHTABOVELEVEL_PARAM)?.Set(M(2.7));
                }
                catch (Exception e) { setupNotes.Add("podhľad pre rodiny na strop: " + e.Message); }
                tx.Commit();
            }
            doc.Regenerate();
            if (wall != null)
            {
                foreach (ShellLayerType side in new[] { ShellLayerType.Interior, ShellLayerType.Exterior })
                {
                    foreach (Reference r in HostObjectUtils.GetSideFaces(wall, side))
                    {
                        if (wall.GetGeometryObjectFromReference(r) is PlanarFace f && f.FaceNormal.Y < -0.99)
                        {
                            wallFace = r;
                            wallFaceY = f.Origin.Y;
                        }
                    }
                }
            }
            if (ceiling != null)
            {
                foreach (Reference r in HostObjectUtils.GetBottomFaces(ceiling))
                {
                    if (ceiling.GetGeometryObjectFromReference(r) is PlanarFace f)
                    {
                        ceilingFace = r;
                        ceilingZ = f.Origin.Z;
                    }
                }
            }
        }

        private ElementId DefaultType(ElementTypeGroup group, Type cls)
        {
            ElementId id = doc.GetDefaultElementTypeId(group);
            if (id != null && id != ElementId.InvalidElementId) return id;
            Element e = new FilteredElementCollector(doc).OfClass(cls).FirstElement();
            if (e == null) throw new InvalidOperationException("v projekte nie je typ " + cls.Name);
            return e.Id;
        }

        private static CurveLoop Square(XYZ centre, double side, double z)
        {
            double h = side / 2;
            var p = new[]
            {
                new XYZ(centre.X - h, centre.Y - h, z), new XYZ(centre.X + h, centre.Y - h, z),
                new XYZ(centre.X + h, centre.Y + h, z), new XYZ(centre.X - h, centre.Y + h, z),
            };
            var loop = new CurveLoop();
            for (int i = 0; i < 4; i++) loop.Append(Line.CreateBound(p[i], p[(i + 1) % 4]));
            return loop;
        }

        private static void Quiet(Transaction tx)
        {
            FailureHandlingOptions o = tx.GetFailureHandlingOptions();
            o.SetFailuresPreprocessor(new QuietFailures());
            o.SetClearAfterRollback(true);
            tx.SetFailureHandlingOptions(o);
        }

        /// <summary>Warnings of the scratch project are no matter: dropped.</summary>
        private sealed class QuietFailures : IFailuresPreprocessor
        {
            public FailureProcessingResult PreprocessFailures(FailuresAccessor a)
            {
                foreach (FailureMessageAccessor f in a.GetFailureMessages())
                {
                    if (f.GetSeverity() == FailureSeverity.Warning) a.DeleteWarning(f);
                }
                return FailureProcessingResult.Continue;
            }
        }

        private sealed class LoadOptions : IFamilyLoadOptions
        {
            public bool OnFamilyFound(bool familyInUse, out bool overwriteParameterValues)
            {
                overwriteParameterValues = true;
                return true;
            }

            public bool OnSharedFamilyFound(Family sharedFamily, bool familyInUse, out FamilySource source,
                out bool overwriteParameterValues)
            {
                source = FamilySource.Family;
                overwriteParameterValues = true;
                return true;
            }
        }

        /// <summary>The result of one family: its file's text and counts.</summary>
        public sealed class Result
        {
            public string Json;
            public string FamilyName;
            public int Types;
            public int Failed;
            public List<string> Notes = new List<string>();
        }

        /// <summary>How a family is placed in the scratch project.</summary>
        private enum Mode { Level, Wall, WallFace, Floor, Ceiling, CeilingFace, WorkPlane }

        /// <summary>Export the family file `path`: nothing of it stays in the scratch project.</summary>
        public Result Export(string path)
        {
            var result = new Result();
            var json = new Json();
            using (var tx = new Transaction(doc, "CreaBIM: export rodiny"))
            {
                tx.Start();
                Quiet(tx);
                try
                {
                    if (!doc.LoadFamily(path, new LoadOptions(), out Family fam) || fam == null)
                    {
                        throw new InvalidOperationException("Revit rodinu nenačítal (nie je to rodina, ktorú možno vložiť do projektu?)");
                    }
                    int catalogue = LoadCatalogue(path, result.Notes);
                    List<FamilySymbol> symbols = fam.GetFamilySymbolIds().Select(id => doc.GetElement(id))
                        .OfType<FamilySymbol>().OrderBy(s => s.Name, StringComparer.CurrentCulture).ToList();
                    Category cat = fam.FamilyCategory;
                    string bic = cat == null ? "" : cat.BuiltInCategory.ToString();
                    int hosting = fam.get_Parameter(BuiltInParameter.FAMILY_HOSTING_BEHAVIOR)?.AsInteger() ?? 0;
                    FamilyPlacementType placement = fam.FamilyPlacementType;
                    Mode mode = ModeOf(hosting, placement, bic);
                    result.FamilyName = fam.Name;

                    json.Begin()
                        .Field("format", Format)
                        .Field("version", (long)Version)
                        .Field("revit", app.VersionNumber)
                        .Field("revitBuild", app.VersionBuild)
                        .Field("language", app.Language.ToString())
                        .Field("exported", DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ"))
                        .Field("file", Path.GetFileName(path))
                        .Field("path", path)
                        .Field("sha256", Sha256(path))
                        .Field("family", fam.Name)
                        .Field("category", bic)
                        .Field("categoryName", cat?.Name ?? "")
                        .Field("placement", placement.ToString())
                        .Field("hosting", HostingName(hosting))
                        .Field("placedOn", mode.ToString())
                        .Field("ceilingHeight", Math.Round((ceilingZ - lz) * Ft, 4))
                        .Field("typeCatalogue", (long)catalogue)
                        .Field("typesTotal", (long)symbols.Count);
                    if (symbols.Count > MaxTypes)
                    {
                        result.Notes.Add($"rodina má {symbols.Count} typov, prevedených je prvých {MaxTypes}");
                        symbols = symbols.Take(MaxTypes).ToList();
                    }
                    json.Key("types").BeginArray();
                    foreach (FamilySymbol s in symbols)
                    {
                        try
                        {
                            ExportType(json, s, mode);
                            result.Types++;
                        }
                        catch (Exception e)
                        {
                            result.Failed++;
                            result.Notes.Add($"typ {s.Name}: {e.Message}");
                        }
                    }
                    json.EndArray();
                    json.Key("notes").BeginArray();
                    foreach (string n in setupNotes.Concat(result.Notes)) json.Value(n);
                    json.EndArray();
                    json.End();
                    result.Json = json.ToString();
                }
                finally
                {
                    // nothing of the family stays: the next one starts clean
                    if (tx.HasStarted()) tx.RollBack();
                }
            }
            return result;
        }

        /// <summary>
        /// A type catalogue beside the family (`name.txt`): each of its types
        /// loaded too (up to <see cref="MaxTypes"/>). The number of its types.
        /// </summary>
        private int LoadCatalogue(string path, List<string> notes)
        {
            string txt = Path.ChangeExtension(path, ".txt");
            if (!File.Exists(txt)) return 0;
            var names = new List<string>();
            foreach (string line in File.ReadLines(txt).Skip(1))
            {
                string name = FirstField(line);
                if (!string.IsNullOrWhiteSpace(name)) names.Add(name);
            }
            int loaded = 0;
            foreach (string n in names.Take(MaxTypes))
            {
                try
                {
                    if (doc.LoadFamilySymbol(path, n, new LoadOptions(), out FamilySymbol _)) loaded++;
                }
                catch (Exception e)
                {
                    notes.Add($"typ {n} z katalógu typov: {e.Message}");
                }
            }
            if (names.Count > MaxTypes)
            {
                notes.Add($"katalóg typov má {names.Count} typov, načítaných je prvých {MaxTypes}");
            }
            return names.Count;
        }

        private static string FirstField(string line)
        {
            line = line.Trim();
            if (line.StartsWith("\""))
            {
                int end = line.IndexOf('"', 1);
                return end > 0 ? line.Substring(1, end - 1) : line.Trim('"');
            }
            int comma = line.IndexOf(',');
            return comma >= 0 ? line.Substring(0, comma) : line;
        }

        private static string HostingName(int h)
        {
            switch (h)
            {
                case 1: return "wall";
                case 2: return "floor";
                case 3: return "ceiling";
                case 4: return "roof";
                case 5: return "face";
                default: return "none";
            }
        }

        /// <summary>Categories whose face-based families go on a ceiling, not a wall.</summary>
        private static bool CeilingCategory(string bic)
        {
            switch (bic)
            {
                case "OST_LightingFixtures":
                case "OST_DuctTerminal":
                case "OST_FireAlarmDevices":
                case "OST_Sprinklers":
                case "OST_SecurityDevices":
                    return true;
                default:
                    return false;
            }
        }

        private static Mode ModeOf(int hosting, FamilyPlacementType placement, string bic)
        {
            switch (hosting)
            {
                case 1: return Mode.Wall;
                case 2: return Mode.Floor;
                case 3: return Mode.Ceiling;
                case 5: return CeilingCategory(bic) ? Mode.CeilingFace : Mode.WallFace;
            }
            return placement == FamilyPlacementType.WorkPlaneBased ? Mode.WorkPlane : Mode.Level;
        }

        /// <summary>One instance of `s` placed as its family wants; the frame's origin.</summary>
        private FamilyInstance Place(FamilySymbol s, Mode mode, out XYZ origin)
        {
            var create = doc.Create;
            switch (mode)
            {
                case Mode.Wall:
                    Need(wall, "stena");
                    origin = new XYZ(WallAt.X, wallFaceY, lz);
                    return create.NewFamilyInstance(new XYZ(WallAt.X, 0, lz), s, wall, level, StructuralType.NonStructural);
                case Mode.WallFace:
                    Need(wallFace, "stena");
                    origin = new XYZ(WallAt.X, wallFaceY, lz);
                    return create.NewFamilyInstance(wallFace, new XYZ(WallAt.X, wallFaceY, lz), XYZ.BasisX, s);
                case Mode.Floor:
                    Need(floor, "podlaha");
                    origin = new XYZ(FloorAt.X, FloorAt.Y, lz);
                    return create.NewFamilyInstance(new XYZ(FloorAt.X, FloorAt.Y, lz), s, floor, level, StructuralType.NonStructural);
                case Mode.Ceiling:
                    Need(ceiling, "podhľad");
                    origin = new XYZ(CeilingAt.X, CeilingAt.Y, lz);
                    return create.NewFamilyInstance(new XYZ(CeilingAt.X, CeilingAt.Y, ceilingZ), s, ceiling, level, StructuralType.NonStructural);
                case Mode.CeilingFace:
                    Need(ceilingFace, "podhľad");
                    origin = new XYZ(CeilingAt.X, CeilingAt.Y, lz);
                    return create.NewFamilyInstance(ceilingFace, new XYZ(CeilingAt.X, CeilingAt.Y, ceilingZ), XYZ.BasisX, s);
                case Mode.WorkPlane:
                    origin = new XYZ(0, 0, lz);
                    try
                    {
                        return create.NewFamilyInstance(new XYZ(0, 0, lz), s, level, StructuralType.NonStructural);
                    }
                    catch (Exception)
                    {
                        return create.NewFamilyInstance(level.GetPlaneReference(), new XYZ(0, 0, lz), XYZ.BasisX, s);
                    }
                default:
                    origin = new XYZ(0, 0, lz);
                    return create.NewFamilyInstance(new XYZ(0, 0, lz), s, level, StructuralType.NonStructural);
            }
        }

        private static void Need(object host, string what)
        {
            if (host == null) throw new InvalidOperationException($"rodina potrebuje hostiteľa ({what}), ktorý sa v pomocnom projekte nepodarilo vytvoriť");
        }

        private void ExportType(Json json, FamilySymbol s, Mode mode)
        {
            if (!s.IsActive)
            {
                s.Activate();
                doc.Regenerate();
            }
            FamilyInstance fi = Place(s, mode, out XYZ origin);
            doc.Regenerate();
            try
            {
                var notes = new List<string>();
                var shape = new Shape(doc, fi.Category ?? s.Category);
                GeometryElement ge = fi.get_Geometry(new Options
                {
                    DetailLevel = ViewDetailLevel.Fine,
                    ComputeReferences = false,
                    IncludeNonVisibleObjects = false,
                });
                shape.Collect(ge, 0.4);
                if (shape.Triangles > CoarseAbove)
                {
                    notes.Add($"tvar má {shape.Triangles} trojuholníkov, prevedený hrubšie");
                    shape = new Shape(doc, fi.Category ?? s.Category);
                    shape.Collect(fi.get_Geometry(new Options { DetailLevel = ViewDetailLevel.Fine }), 0.0);
                }
                // a family on a wall stands on its room side (−y)
                bool turn = (mode == Mode.Wall) && shape.MeanY > 0;
                var frame = new Frame(origin, turn, new XYZ(WallAt.X, 0, 0));

                json.Begin().Field("name", s.Name);
                Text(json, "manufacturer", s, fi, BuiltInParameter.ALL_MODEL_MANUFACTURER);
                Text(json, "model", s, fi, BuiltInParameter.ALL_MODEL_MODEL);
                Text(json, "url", s, fi, BuiltInParameter.ALL_MODEL_URL);
                Text(json, "description", s, fi, BuiltInParameter.ALL_MODEL_DESCRIPTION);
                Text(json, "typeComments", s, fi, BuiltInParameter.ALL_MODEL_TYPE_COMMENTS);
                Text(json, "typeMark", s, fi, BuiltInParameter.ALL_MODEL_TYPE_MARK);
                // these built-in parameters are not in every Revit version's API
                Text(json, "omniClass", s, fi, "OMNICLASS_CODE");
                Text(json, "assemblyCode", s, fi, "UNIFORMAT_CODE");
                json.Field("ifcExportAs", Lookup(s, fi, "IfcExportAs", BuiltInParameter.IFC_EXPORT_ELEMENT_TYPE_AS));
                json.Field("ifcExportType", Lookup(s, fi, "IfcExportType", BuiltInParameter.IFC_EXPORT_PREDEFINEDTYPE_TYPE));
                json.Field("turned", turn);

                json.Key("parameters").BeginArray();
                Parameters(json, s, false);
                Parameters(json, fi, true);
                json.EndArray();

                json.Key("parts").BeginArray();
                foreach (Shape.Part p in shape.Parts) p.Write(json, frame);
                json.EndArray();

                json.Key("connectors").BeginArray();
                Connectors(json, fi, frame, notes);
                json.EndArray();

                json.Key("notes").BeginArray();
                foreach (string n in notes) json.Value(n);
                json.EndArray();
                json.End();
            }
            finally
            {
                doc.Delete(fi.Id);
            }
        }

        private static void Text(Json json, string key, FamilySymbol s, FamilyInstance fi, BuiltInParameter bip)
        {
            string v = s.get_Parameter(bip)?.AsString();
            if (string.IsNullOrWhiteSpace(v)) v = fi.get_Parameter(bip)?.AsString();
            json.Field(key, (v ?? "").Trim());
        }

        private static void Text(Json json, string key, FamilySymbol s, FamilyInstance fi, string bipName)
        {
            if (Enum.TryParse(bipName, out BuiltInParameter bip)) Text(json, key, s, fi, bip);
            else json.Field(key, "");
        }

        private static string Lookup(FamilySymbol s, FamilyInstance fi, string name, BuiltInParameter bip)
        {
            foreach (Element e in new Element[] { s, fi })
            {
                string v = e.LookupParameter(name)?.AsString();
                if (string.IsNullOrWhiteSpace(v))
                {
                    try { v = e.get_Parameter(bip)?.AsString(); } catch (Exception) { v = null; }
                }
                if (!string.IsNullOrWhiteSpace(v)) return v.Trim();
            }
            return "";
        }

        /// <summary>Every parameter of `e` with a value: as Revit shows it, and in SI units.</summary>
        private static void Parameters(Json json, Element e, bool instance)
        {
            var rows = new List<Parameter>();
            foreach (Parameter p in e.Parameters)
            {
                if (p?.Definition != null && p.HasValue) rows.Add(p);
            }
            foreach (Parameter p in rows.OrderBy(p => p.Definition.Name, StringComparer.CurrentCulture))
            {
                string shown;
                try { shown = p.AsValueString() ?? p.AsString() ?? ""; } catch (Exception) { shown = ""; }
                json.Begin().Field("name", p.Definition.Name).Field("value", shown);
                if (instance) json.Field("instance", true);
                try
                {
                    switch (p.StorageType)
                    {
                        case StorageType.Double:
                            double v = p.AsDouble();
                            try
                            {
                                ForgeTypeId u = p.GetUnitTypeId();
                                json.Field("number", UnitUtils.ConvertFromInternalUnits(v, u)).Field("unit", u.TypeId);
                            }
                            catch (Exception)
                            {
                                json.Field("number", v);
                            }
                            break;
                        case StorageType.Integer:
                            json.Field("number", (long)p.AsInteger());
                            break;
                        case StorageType.String:
                            json.Field("text", p.AsString() ?? "");
                            break;
                    }
                }
                catch (Exception)
                {
                    // a value Revit will not give: what it shows is enough
                }
                json.End();
            }
        }

        /// <summary>The MEP connectors of the placed instance, in the frame.</summary>
        private static void Connectors(Json json, FamilyInstance fi, Frame frame, List<string> notes)
        {
            ConnectorSet set;
            try { set = fi.MEPModel?.ConnectorManager?.Connectors; } catch (Exception) { set = null; }
            if (set == null) return;
            foreach (Connector c in set)
            {
                try
                {
                    json.Begin().Field("domain", c.Domain.ToString());
                    string system = "";
                    try
                    {
                        if (c.Domain == Domain.DomainPiping) system = c.PipeSystemType.ToString();
                        else if (c.Domain == Domain.DomainHvac) system = c.DuctSystemType.ToString();
                        else if (c.Domain == Domain.DomainElectrical) system = c.ElectricalSystemType.ToString();
                    }
                    catch (Exception) { }
                    json.Field("system", system);
                    string shape = "";
                    try { shape = c.Shape.ToString(); } catch (Exception) { }
                    json.Field("shape", shape);
                    try
                    {
                        if (c.Shape == ConnectorProfileType.Round) json.Field("diameter", Math.Round(2 * c.Radius * Ft, 5));
                        else if (c.Shape == ConnectorProfileType.Rectangular || c.Shape == ConnectorProfileType.Oval)
                            json.Field("width", Math.Round(c.Width * Ft, 5)).Field("height", Math.Round(c.Height * Ft, 5));
                    }
                    catch (Exception) { }
                    try
                    {
                        if (c.Domain == Domain.DomainPiping || c.Domain == Domain.DomainHvac)
                            json.Field("flow", c.Direction.ToString());
                    }
                    catch (Exception) { }
                    string description = "";
                    try { description = c.Description ?? ""; } catch (Exception) { }
                    json.Field("description", description);
                    if (c.Domain == Domain.DomainElectrical) Electrical(json, c);
                    double[] at = frame.Point(c.Origin);
                    double[] dir = frame.Direction(c.CoordinateSystem.BasisZ);
                    json.Numbers("origin", at, 3, 5).Numbers("direction", dir, 3, 5);
                    json.End();
                }
                catch (Exception e)
                {
                    notes.Add("pripojenie: " + e.Message);
                    json.End();
                }
            }
        }

        /// <summary>Voltage, apparent load and poles of an electrical connector, as the family gives them.</summary>
        private static void Electrical(Json json, Connector c)
        {
            if (!(c.GetMEPConnectorInfo() is MEPFamilyConnectorInfo info)) return;
            void Put(string key, BuiltInParameter bip, ForgeTypeId unit)
            {
                try
                {
                    ParameterValue v = info.GetConnectorParameterValue(new ElementId(bip));
                    if (v is DoubleParameterValue d)
                        json.Field(key, unit == null ? d.Value : UnitUtils.ConvertFromInternalUnits(d.Value, unit));
                    else if (v is IntegerParameterValue i) json.Field(key, (long)i.Value);
                }
                catch (Exception) { }
            }
            Put("voltage", BuiltInParameter.RBS_ELEC_VOLTAGE, UnitTypeId.Volts);
            Put("apparentLoad", BuiltInParameter.RBS_ELEC_APPARENT_LOAD, UnitTypeId.VoltAmperes);
            Put("poles", BuiltInParameter.RBS_ELEC_NUMBER_OF_POLES, null);
        }

        private static string Sha256(string path)
        {
            using (var sha = SHA256.Create())
            using (FileStream f = File.OpenRead(path))
            {
                return string.Concat(sha.ComputeHash(f).Select(b => b.ToString("x2")));
            }
        }

        /// <summary>From the scratch project's axes to the object's, in metres.</summary>
        internal sealed class Frame
        {
            private readonly XYZ origin;
            private readonly bool turn;
            private readonly XYZ pivot;

            public Frame(XYZ origin, bool turn, XYZ pivot)
            {
                this.origin = origin;
                this.turn = turn;
                this.pivot = pivot;
            }

            public double[] Point(XYZ p)
            {
                double x = p.X, y = p.Y;
                if (turn)
                {
                    x = 2 * pivot.X - x;
                    y = 2 * pivot.Y - y;
                }
                return new[] { (x - origin.X) * Ft, (y - origin.Y) * Ft, (p.Z - origin.Z) * Ft };
            }

            public double[] Direction(XYZ d)
            {
                return turn ? new[] { -d.X, -d.Y, d.Z } : new[] { d.X, d.Y, d.Z };
            }
        }

        /// <summary>The triangles of an instance, one part per material.</summary>
        internal sealed class Shape
        {
            private readonly Document doc;
            private readonly ElementId categoryMaterial;
            private readonly Dictionary<long, Part> parts = new Dictionary<long, Part>();
            public int Triangles;
            private double sumY;
            private long countY;

            public Shape(Document doc, Category category)
            {
                this.doc = doc;
                categoryMaterial = category?.Material?.Id ?? ElementId.InvalidElementId;
            }

            public IEnumerable<Part> Parts => parts.Values.OrderBy(p => p.Name, StringComparer.CurrentCulture);
            public double MeanY => countY == 0 ? 0 : sumY / countY;

            public void Collect(GeometryElement ge, double lod)
            {
                if (ge == null) return;
                foreach (GeometryObject o in ge)
                {
                    switch (o)
                    {
                        case Solid s when s.Faces.Size > 0:
                            foreach (Face f in s.Faces)
                            {
                                Mesh m = f.Triangulate(lod);
                                if (m != null) Add(m, f.MaterialElementId);
                            }
                            break;
                        case Mesh m:
                            Add(m, m.MaterialElementId);
                            break;
                        case GeometryInstance gi:
                            Collect(gi.GetInstanceGeometry(), lod);
                            break;
                    }
                }
            }

            private void Add(Mesh m, ElementId material)
            {
                if (material == null || material == ElementId.InvalidElementId) material = categoryMaterial;
                long key = IdValue(material);
                if (!parts.TryGetValue(key, out Part part))
                {
                    part = new Part(doc.GetElement(material) as Material);
                    parts.Add(key, part);
                }
                IList<XYZ> v = m.Vertices;
                for (int i = 0; i < m.NumTriangles; i++)
                {
                    MeshTriangle t = m.get_Triangle(i);
                    XYZ a = v[(int)t.get_Index(0)], b = v[(int)t.get_Index(1)], c = v[(int)t.get_Index(2)];
                    part.Triangle(a, b, c);
                    sumY += a.Y + b.Y + c.Y;
                    countY += 3;
                    Triangles++;
                }
            }

            private static long IdValue(ElementId id)
            {
#if REVIT2024_OR_GREATER
                return id.Value;
#else
                return id.IntegerValue;
#endif
            }

            internal sealed class Part
            {
                public readonly string Name;
                private readonly int[] color;
                private readonly int transparency;
                private readonly List<XYZ> points = new List<XYZ>();
                private readonly List<int> triangles = new List<int>();
                private readonly Dictionary<(long, long, long), int> index = new Dictionary<(long, long, long), int>();

                public Part(Material m)
                {
                    Name = m?.Name ?? "";
                    if (m != null && m.Color != null && m.Color.IsValid)
                        color = new[] { (int)m.Color.Red, m.Color.Green, m.Color.Blue };
                    transparency = m?.Transparency ?? 0;
                }

                public void Triangle(XYZ a, XYZ b, XYZ c)
                {
                    int ia = Point(a), ib = Point(b), ic = Point(c);
                    if (ia == ib || ib == ic || ia == ic) return;
                    triangles.Add(ia);
                    triangles.Add(ib);
                    triangles.Add(ic);
                }

                private int Point(XYZ p)
                {
                    // 0.01 mm apart is the same point
                    var key = ((long)Math.Round(p.X * Ft * 1e5), (long)Math.Round(p.Y * Ft * 1e5), (long)Math.Round(p.Z * Ft * 1e5));
                    if (!index.TryGetValue(key, out int i))
                    {
                        i = points.Count;
                        points.Add(p);
                        index.Add(key, i);
                    }
                    return i;
                }

                public void Write(Json json, Frame frame)
                {
                    if (triangles.Count == 0) return;
                    var xyz = new double[points.Count * 3];
                    for (int i = 0; i < points.Count; i++)
                    {
                        double[] q = frame.Point(points[i]);
                        xyz[3 * i] = q[0];
                        xyz[3 * i + 1] = q[1];
                        xyz[3 * i + 2] = q[2];
                    }
                    json.Begin().Field("material", Name);
                    if (color != null) json.Ints("color", color, 3);
                    json.Field("transparency", (long)transparency);
                    json.Numbers("vertices", xyz, xyz.Length, 5);
                    int[] t = triangles.ToArray();
                    json.Ints("triangles", t, t.Length);
                    json.End();
                }
            }
        }
    }
}
