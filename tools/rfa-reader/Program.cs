using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using OpenMcdf;
using RvtIO.Scene;

namespace CreaBim.RfaReader
{
    /// <summary>
    /// creabim-rfa &lt;family.rfa&gt; &lt;out.json&gt;: the family read without Revit.
    /// The output holds, as RvtIO gives them, the scene of the family at its
    /// saved type (metres), the types with their parameters and the shapes
    /// RvtIO computes for the others or why it does not, what it could not
    /// read, and the family's PartAtom (the XML Revit writes into every
    /// family: its category and each type's parameters as Revit shows them).
    /// CreaBIM turns this into objects of its library (creabim-ifc
    /// import/rfa.rs). Exit 0 done, 2 not read.
    /// </summary>
    internal static class Program
    {
        public const string Format = "creabim-rfa-read";
        public const int Version = 1;

        private static int Main(string[] args)
        {
            if (args.Length != 2)
            {
                Console.Error.WriteLine("usage: creabim-rfa <family.rfa> <out.json>");
                return 1;
            }
            string path = args[0];
            try
            {
                RvtSceneResult r = RvtSceneReader.Read(path, new RvtSceneOptions { FineCircularEdges = true });
                var o = new JsonSerializerOptions { WriteIndented = false, IncludeFields = false };
                var root = new JsonObject
                {
                    ["format"] = Format,
                    ["version"] = Version,
                    ["reader"] = "RvtIO " + typeof(RvtSceneReader).Assembly.GetName().Version,
                    ["file"] = Path.GetFileName(path),
                    ["partAtom"] = PartAtom(path),
                    ["scene"] = JsonSerializer.SerializeToNode(r.Document, r.Document.GetType(), o),
                    ["familyTypes"] = r.FamilyTypes == null ? null : JsonSerializer.SerializeToNode(r.FamilyTypes, r.FamilyTypes.GetType(), o),
                    ["diagnostics"] = JsonSerializer.SerializeToNode(r.Diagnostics, r.Diagnostics.GetType(), o),
                };
                File.WriteAllText(args[1], root.ToJsonString(o), new UTF8Encoding(false));
                return 0;
            }
            catch (Exception e)
            {
                Console.Error.WriteLine(e.Message);
                return 2;
            }
        }

        /// <summary>The PartAtom stream of the family file, as text.</summary>
        private static string PartAtom(string path)
        {
            try
            {
                using (RootStorage root = RootStorage.OpenRead(path))
                using (CfbStream s = root.OpenStream("PartAtom"))
                using (var reader = new StreamReader(s, Encoding.UTF8))
                {
                    return reader.ReadToEnd();
                }
            }
            catch (Exception)
            {
                return null;
            }
        }
    }
}
