// Prints FreeMarker 2.3.32's built-in names (BuiltIn.BUILT_INS_BY_NAME) with the parse-time category of each, by
// reflection on the real freemarker-2.3.32.jar, for generators/gen_builtins.py. One line per name, sorted as
// BuiltIn.newBuiltIn sorts them: "<name> <category> <class>"; the class is the one picked at incompatible_improvements
// 2.3.0 (ICIChainMember.getPreviousICIChainMember while the minimum version is above it). Then the setting names
// #setting accepts and the ones Configuration knows, and the special variable names (BuiltinVariable).
import java.lang.reflect.*;
import java.util.*;

public class Builtins {
    static boolean is(Class<?> c, String name) throws Exception {
        return Class.forName("freemarker.core." + name).isAssignableFrom(c);
    }

    static String category(Object bi) throws Exception {
        Class<?> c = bi.getClass();
        if (is(c, "BuiltInForLoopVariable")) return "LoopVariable";
        if (is(c, "BuiltInBannedWhenAutoEscaping")) return "BannedWhenAutoEscaping";
        if (is(c, "MarkupOutputFormatBoundBuiltIn")) return "MarkupOutputFormatBound";
        if (is(c, "OutputFormatBoundBuiltIn")) return "OutputFormatBound";
        if (is(c, "BuiltInWithParseTimeParameters")) {
            Method m = Class.forName("freemarker.core.BuiltInWithParseTimeParameters")
                    .getDeclaredMethod("isLocalLambdaParameterSupported");
            m.setAccessible(true);
            return ((Boolean) m.invoke(bi)) ? "ParseTimeLambdaParameters" : "ParseTimeParameters";
        }
        if (is(c, "BuiltInWithDirectCallOptimization")) return "DirectCallOptimization";
        if (is(c, "SpecialBuiltIn")) throw new AssertionError("unknown special " + c);
        return "Plain";
    }

    public static void main(String[] a) throws Exception {
        Class<?> bic = Class.forName("freemarker.core.BuiltIn");
        Field f = bic.getDeclaredField("BUILT_INS_BY_NAME");
        f.setAccessible(true);
        Map<String, Object> m = (Map<String, Object>) f.get(null);
        Class<?> ici = Class.forName("freemarker.core.ICIChainMember");
        Method min = ici.getDeclaredMethod("getMinimumICIVersion");
        Method prev = ici.getDeclaredMethod("getPreviousICIChainMember");
        min.setAccessible(true);
        prev.setAccessible(true);
        List<String> names = new ArrayList<>(m.keySet());
        Collections.sort(names);
        for (String n : names) {
            Object bi = m.get(n);
            String cat = category(bi);
            while (ici.isInstance(bi) && (Integer) min.invoke(bi) > 2003000) {
                bi = prev.invoke(bi);
                if (!category(bi).equals(cat)) throw new AssertionError("category changes along the ICI chain: " + n);
            }
            String cls = bi.getClass().getName();
            System.out.println(n + " " + cat + " " + cls.substring(cls.lastIndexOf('.') + 1));
        }
        // PropertySetting.SETTING_NAMES, then the Configuration's setting names (camel case, then legacy), as
        // PropertySetting's error message consults them.
        Field sn = Class.forName("freemarker.core.PropertySetting").getDeclaredField("SETTING_NAMES");
        sn.setAccessible(true);
        System.out.println("#settings " + String.join(" ", (String[]) sn.get(null)));
        Field sv = Class.forName("freemarker.core.BuiltinVariable").getDeclaredField("SPEC_VAR_NAMES");
        sv.setAccessible(true);
        System.out.println("#specvars " + String.join(" ", (String[]) sv.get(null)));
        freemarker.template.Configuration cfg = new freemarker.template.Configuration(
                freemarker.template.Configuration.VERSION_2_3_0);
        System.out.println("#cfgsettings " + String.join(" ", new TreeSet<>(cfg.getSettingNames(true)))
                + " " + String.join(" ", new TreeSet<>(cfg.getSettingNames(false))));
    }
}
