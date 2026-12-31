using System;
using System.Globalization;
using System.Text;

namespace CreaBim.RevitExport
{
    /// <summary>
    /// A small JSON writer (no package needed on .NET Framework 4.8): numbers
    /// in the invariant culture, text escaped per RFC 8259.
    /// </summary>
    internal sealed class Json
    {
        private readonly StringBuilder sb = new StringBuilder();
        private bool first = true;

        public override string ToString() => sb.ToString();

        private void Sep()
        {
            if (!first) sb.Append(',');
            first = false;
        }

        public Json Begin() { Sep(); sb.Append('{'); first = true; return this; }
        public Json End() { sb.Append('}'); first = false; return this; }
        public Json BeginArray() { Sep(); sb.Append('['); first = true; return this; }
        public Json EndArray() { sb.Append(']'); first = false; return this; }

        public Json Key(string k)
        {
            Sep();
            Str(k);
            sb.Append(':');
            first = true;
            return this;
        }

        public Json Value(string s)
        {
            Sep();
            if (s == null) sb.Append("null"); else Str(s);
            return this;
        }

        public Json Value(double d)
        {
            Sep();
            Num(d);
            return this;
        }

        public Json Value(long n)
        {
            Sep();
            sb.Append(n.ToString(CultureInfo.InvariantCulture));
            return this;
        }

        public Json Value(bool b)
        {
            Sep();
            sb.Append(b ? "true" : "false");
            return this;
        }

        public Json Field(string k, string v) => Key(k).Value(v);
        public Json Field(string k, double v) => Key(k).Value(v);
        public Json Field(string k, long v) => Key(k).Value(v);
        public Json Field(string k, bool v) => Key(k).Value(v);

        /// <summary>Several numbers, rounded to `digits` decimals.</summary>
        public Json Numbers(string k, double[] values, int count, int digits)
        {
            Key(k);
            BeginArray();
            for (int i = 0; i < count; i++)
            {
                Sep();
                Num(Math.Round(values[i], digits));
            }
            return EndArray();
        }

        public Json Ints(string k, int[] values, int count)
        {
            Key(k);
            BeginArray();
            for (int i = 0; i < count; i++)
            {
                Sep();
                sb.Append(values[i].ToString(CultureInfo.InvariantCulture));
            }
            return EndArray();
        }

        private void Num(double d)
        {
            if (double.IsNaN(d) || double.IsInfinity(d))
            {
                sb.Append("null");
                return;
            }
            if (d == 0) d = 0; // no "-0"
            sb.Append(d.ToString("R", CultureInfo.InvariantCulture));
        }

        private void Str(string s)
        {
            sb.Append('"');
            foreach (char c in s)
            {
                switch (c)
                {
                    case '"': sb.Append("\\\""); break;
                    case '\\': sb.Append("\\\\"); break;
                    case '\n': sb.Append("\\n"); break;
                    case '\r': sb.Append("\\r"); break;
                    case '\t': sb.Append("\\t"); break;
                    default:
                        if (c < 0x20) sb.Append("\\u").Append(((int)c).ToString("x4"));
                        else sb.Append(c);
                        break;
                }
            }
            sb.Append('"');
        }
    }
}
