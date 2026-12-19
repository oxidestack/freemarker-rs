// Renders templates with the real Apache FreeMarker 2.3.32, configured the way Keycloak 26.5.3's
// DefaultFreeMarkerProvider configures it (services/.../theme/freemarker/DefaultFreeMarkerProvider.java:57-67):
// a `new Configuration()` per template (incompatible_improvements 2.3.0 and every other default), HTMLOutputFormat
// when the template name ends with `.ftl` (case-insensitive), a URLTemplateLoader over the template directory, and
// UTF-8. It prints what the Rust port must reproduce.
//
// Input (stdin): a JSON array of cases, each
//   {"dir": "<directory, relative to the repository root>", "template": "<name in it>", "model": {...}}
// or, for a template written inline,
//   {"template": "<name>", "source": "<template text>", "model": {...}};
// with both "dir" and "source", the inline template is found first and the templates it imports or includes come
// from "dir" (a MultiTemplateLoader), so a driver template can call the macros of a theme file.
// "settings" (optional) are Configuration settings applied on top of Keycloak's (cfg.setSetting), for exercising
// parser options Keycloak leaves at their defaults. With "parseOnly": true, the template is only loaded (parsed), and the result is {"parsed": true}.
// "model" is the data model; JSON objects become LinkedHashMaps, arrays ArrayLists, numbers Integer, Long,
// BigInteger or Double (Jackson's defaults), as `template.process` receives them from a Map-based Keycloak model.
// An object {"$method": {"<key>": <result>, ...}} becomes a TemplateMethodModelEx stub (what Keycloak's `msg`,
// `kcSanitize` and bean methods are): a call's key is its arguments' string forms joined with ","; the result is that
// entry, else the "*" entry, else (with "$echo": true) the key in brackets, "[key]", else null, converted like the model.
// Output (stdout): a JSON array, per case {"output": "..."} or {"error": "<exception class>: <message>"}.
//
// Run: ./reference.sh < cases.json

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import com.fasterxml.jackson.databind.node.ArrayNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import freemarker.cache.MultiTemplateLoader;
import freemarker.cache.TemplateLoader;
import freemarker.cache.URLTemplateLoader;
import freemarker.core.HTMLOutputFormat;
import freemarker.template.Configuration;
import freemarker.template.Template;
import freemarker.template.TemplateBooleanModel;
import freemarker.template.TemplateMethodModelEx;
import freemarker.template.TemplateModelException;
import freemarker.template.TemplateNumberModel;
import freemarker.template.TemplateScalarModel;

import java.io.File;
import java.io.StringWriter;
import java.io.Writer;
import java.net.MalformedURLException;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

public class Reference {
    /** Keycloak's ThemeTemplateLoader: a URLTemplateLoader whose `getURL` answers null for a missing template. */
    static class DirectoryTemplateLoader extends URLTemplateLoader {
        private final File dir;

        DirectoryTemplateLoader(File dir) {
            this.dir = dir;
        }

        @Override
        protected URL getURL(String name) {
            File f = new File(dir, name);
            if (!f.isFile()) {
                return null;
            }
            try {
                return f.toURI().toURL();
            } catch (MalformedURLException e) {
                return null;
            }
        }
    }

    /** A method whose answers are listed in the model (see the header). */
    static class StubMethod implements TemplateMethodModelEx {
        private final JsonNode answers;

        StubMethod(JsonNode answers) {
            this.answers = answers;
        }

        @Override
        public Object exec(@SuppressWarnings("rawtypes") List args) throws TemplateModelException {
            StringBuilder key = new StringBuilder();
            for (int i = 0; i < args.size(); i++) {
                if (i > 0) {
                    key.append(',');
                }
                Object a = args.get(i);
                if (a instanceof TemplateScalarModel) {
                    key.append(((TemplateScalarModel) a).getAsString());
                } else if (a instanceof TemplateNumberModel) {
                    key.append(((TemplateNumberModel) a).getAsNumber());
                } else if (a instanceof TemplateBooleanModel) {
                    key.append(((TemplateBooleanModel) a).getAsBoolean());
                } else {
                    key.append(a);
                }
            }
            JsonNode answer = answers.has(key.toString()) ? answers.get(key.toString()) : answers.get("*");
            if (answer == null && answers.path("$echo").asBoolean(false)) {
                return "[" + key + "]";
            }
            return answer == null ? null : convert(answer);
        }
    }

    /** Jackson's default conversion, plus {"$method": ...} stubs. */
    static Object convert(JsonNode n) {
        if (n.isObject()) {
            if (n.size() == 1 && n.has("$method")) {
                return new StubMethod(n.get("$method"));
            }
            Map<String, Object> m = new LinkedHashMap<>();
            for (Iterator<Map.Entry<String, JsonNode>> it = n.fields(); it.hasNext(); ) {
                Map.Entry<String, JsonNode> e = it.next();
                m.put(e.getKey(), convert(e.getValue()));
            }
            return m;
        }
        if (n.isArray()) {
            List<Object> l = new ArrayList<>();
            for (JsonNode e : n) {
                l.add(convert(e));
            }
            return l;
        }
        if (n.isNull()) {
            return null;
        }
        if (n.isNumber()) {
            return n.numberValue();
        }
        if (n.isBoolean()) {
            return n.booleanValue();
        }
        return n.asText();
    }

    /** DefaultFreeMarkerProvider.getTemplate, with the theme replaced by a directory. */
    @SuppressWarnings("deprecation")
    static Template template(String templateName, File dir, JsonNode settings) throws Exception {
        return template(templateName, new DirectoryTemplateLoader(dir), settings);
    }

    @SuppressWarnings("deprecation")
    static Template template(String templateName, TemplateLoader loader, JsonNode settings) throws Exception {
        Configuration cfg = new Configuration();
        if (settings != null) {
            for (java.util.Iterator<Map.Entry<String, JsonNode>> it = settings.fields(); it.hasNext(); ) {
                Map.Entry<String, JsonNode> s = it.next();
                cfg.setSetting(s.getKey(), s.getValue().asText());
            }
        }
        if (templateName.toLowerCase().endsWith(".ftl")) {
            cfg.setOutputFormat(HTMLOutputFormat.INSTANCE);
        }
        cfg.setTemplateLoader(loader);
        return cfg.getTemplate(templateName, "UTF-8");
    }

    public static void main(String[] args) throws Exception {
        ObjectMapper mapper = new ObjectMapper();
        File root = new File(args.length > 0 ? args[0] : ".");
        JsonNode cases = mapper.readTree(System.in);
        ArrayNode results = mapper.createArrayNode();
        for (JsonNode c : cases) {
            ObjectNode result = results.addObject();
            String name = c.get("template").asText();
            try {
                TemplateLoader loader;
                if (c.has("source")) {
                    Path tmp = Files.createTempDirectory("freemarker-reference");
                    Path file = tmp.resolve(name);
                    Files.createDirectories(file.getParent());
                    Files.write(file, c.get("source").asText().getBytes(StandardCharsets.UTF_8));
                    loader = new DirectoryTemplateLoader(tmp.toFile());
                    if (c.has("dir")) {
                        loader = new MultiTemplateLoader(new TemplateLoader[] {
                                loader, new DirectoryTemplateLoader(new File(root, c.get("dir").asText()))});
                    }
                } else {
                    loader = new DirectoryTemplateLoader(new File(root, c.get("dir").asText()));
                }
                @SuppressWarnings("unchecked")
                Map<String, Object> model = c.has("model")
                        ? (Map<String, Object>) convert(c.get("model"))
                        : new LinkedHashMap<>();
                Template template = template(name, loader, c.get("settings"));
                if (c.path("parseOnly").asBoolean(false)) {
                    result.put("parsed", true);
                    continue;
                }
                Writer out = new StringWriter();
                template.process(model, out);
                result.put("output", out.toString());
            } catch (Exception e) {
                result.put("error", e.getClass().getName() + ": " + e.getMessage());
            }
        }
        mapper.writerWithDefaultPrettyPrinter().writeValue(System.out, results);
        System.out.println();
    }
}
