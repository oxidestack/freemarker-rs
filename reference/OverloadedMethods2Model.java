// `"OverloadedMethods2Model"?new()("inc" | "desc")`: upstream's freemarker.test.templatesuite.models.OverloadedMethods2
// wrapped by the configuration's object wrapper, for the render cases that replay the overloaded-methods-2 template-suite
// templates (tests/render/overloaded2.json). The argument names the method order the case's object_wrapper setting
// gives (DefaultObjectWrapperInc2003020 or DefaultObjectWrapperDesc2003020, from upstream's test sources); it is checked
// against the wrapper, as freemarker-rs's port takes the order from it.

import java.util.List;

import freemarker.core.Environment;
import freemarker.template.ObjectWrapper;
import freemarker.template.TemplateMethodModelEx;
import freemarker.template.TemplateModelException;
import freemarker.test.templatesuite.models.OverloadedMethods2;

public class OverloadedMethods2Model implements TemplateMethodModelEx {
    public Object exec(List args) throws TemplateModelException {
        String order = args.get(0).toString();
        ObjectWrapper ow = Environment.getCurrentEnvironment().getObjectWrapper();
        String expected = order.equals("desc") ? "Desc2003020" : "Inc2003020";
        if (!ow.getClass().getName().endsWith(expected)) {
            throw new TemplateModelException("The object wrapper is " + ow.getClass().getName() + ", not *" + expected);
        }
        return ow.wrap(new OverloadedMethods2());
    }
}
