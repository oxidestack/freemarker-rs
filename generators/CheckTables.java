// Prints FMParser's JavaCC tables by reflection, for generators/gen_jj.py --check: run once with the real
// freemarker-2.3.32.jar's classes and once with the freshly generated ones first on the class path.
import java.lang.reflect.*;
import java.util.*;
public class CheckTables {
  public static void main(String[] a) throws Exception {
    Class<?> p = Class.forName("freemarker.core.FMParser");
    for (int n = 0; n < 5; n++) {
      Field f = p.getDeclaredField("jj_la1_" + n); f.setAccessible(true);
      int[] t = (int[]) f.get(null);
      StringBuilder sb = new StringBuilder();
      for (int x : t) sb.append(Integer.toHexString(x)).append(',');
      System.out.println("la1_" + n + "=" + sb);
    }
    int j3 = 0, j2 = 0;
    for (Method m : p.getDeclaredMethods()) { if (m.getName().startsWith("jj_3")) j3++; if (m.getName().startsWith("jj_2_")) j2++; }
    System.out.println("jj_3=" + j3 + " jj_2=" + j2);
    Class<?> c = Class.forName("freemarker.core.FMParserConstants");
    Field fi = c.getDeclaredField("tokenImage"); fi.setAccessible(true); String[] img = (String[]) fi.get(null);
    System.out.println("tokenImage=" + String.join("\u0001", img));
    Class<?> tm = Class.forName("freemarker.core.FMParserTokenManager");
    for (String fn : new String[]{"jjnewLexState","jjtoToken","jjtoSkip","lexStateNames","jjstrLiteralImages"}) {
      Field f = tm.getDeclaredField(fn); f.setAccessible(true);
      Object v = f.get(null);
      System.out.println(fn + "=" + (v instanceof int[] ? Arrays.toString((int[]) v) : v instanceof long[] ? Arrays.toString((long[]) v) : Arrays.toString((String[]) v)));
    }
  }
}
