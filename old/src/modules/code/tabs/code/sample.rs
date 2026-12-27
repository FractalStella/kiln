pub const CSPROJ: &str = "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n    <TargetFramework>net10.0</TargetFramework>\n    <ImplicitUsings>enable</ImplicitUsings>\n    <Nullable>enable</Nullable>\n  </PropertyGroup>\n</Project>\n";

pub const PROGRAM: &str = "using Tally.Parsing;\n\nvar numbers = Lexer.Numbers(\"4 8 15 16\");\nvar total = 0;\nforeach (var n in numbers)\n{\n    total += n;\n}\nvar x = total - 1;\nConsole.WriteLine($\"Total: {total} {x}\");\nConsole.WriteLine(\"end\");\n";

pub const LEXER: &str = "namespace Tally.Parsing;\n\npublic static class Lexer\n{\n    public static List<int> Numbers(string text)\n    {\n        return text.Split(' ', StringSplitOptions.RemoveEmptyEntries).Select(int.Parse).ToList();\n    }\n}\n";
