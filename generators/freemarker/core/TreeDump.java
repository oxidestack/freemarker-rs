// Prints the element tree FreeMarker 2.3.32 builds for templates (after the post-parse cleanup), for
// generators/record_tree.py. In package freemarker.core to reach TemplateElement's package-private accessors; run with
// the real freemarker-2.3.32.jar on the class path.
//
// Input (stdin): a JSON array of {"name", "source", optional "settings"}; the configuration is Keycloak's (a
// `new Configuration()`, HTMLOutputFormat for names ending with .ftl) plus the settings.
// Output: a JSON array, per case the root node or {"error": "..."}; a node is
// [class, beginLine, beginColumn, endLine, endColumn, text, children...], with the text of a TextBlock or Comment and
// "" otherwise.
package freemarker.core;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import com.fasterxml.jackson.databind.node.ArrayNode;
import freemarker.template.Configuration;
import freemarker.template.Template;

import java.io.StringReader;
import java.util.Iterator;
import java.util.Map;

public class TreeDump {
    static ArrayNode dump(ObjectMapper m, TemplateElement e) {
        ArrayNode n = m.createArrayNode();
        n.add(e.getClass().getSimpleName());
        n.add(e.getBeginLine());
        n.add(e.getBeginColumn());
        n.add(e.getEndLine());
        n.add(e.getEndColumn());
        if (e instanceof TextBlock || e instanceof Comment) {
            n.add((String) e.getParameterValue(0));
        } else {
            n.add("");
        }
        for (int i = 0; i < e.getChildCount(); i++) {
            n.add(dump(m, e.getChild(i)));
        }
        return n;
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] args) throws Exception {
        ObjectMapper m = new ObjectMapper();
        JsonNode cases = m.readTree(System.in);
        ArrayNode out = m.createArrayNode();
        for (JsonNode c : cases) {
            String name = c.get("name").asText();
            try {
                Configuration cfg = new Configuration();
                if (c.has("settings")) {
                    for (Iterator<Map.Entry<String, JsonNode>> it = c.get("settings").fields(); it.hasNext(); ) {
                        Map.Entry<String, JsonNode> s = it.next();
                        cfg.setSetting(s.getKey(), s.getValue().asText());
                    }
                }
                if (name.toLowerCase().endsWith(".ftl")) {
                    cfg.setOutputFormat(HTMLOutputFormat.INSTANCE);
                }
                Template t = new Template(name, name, new StringReader(c.get("source").asText()), cfg);
                out.add(dump(m, (TemplateElement) t.getRootTreeNode()));
            } catch (Exception e) {
                out.addObject().put("error", e.getClass().getName() + ": " + e.getMessage());
            }
        }
        m.writeValue(System.out, out);
    }
}
