//! Java objects as FreeMarker's `DefaultObjectWrapper` (and the `BeansWrapper` it extends) exposes them at
//! incompatible_improvements 2.3.0, Keycloak's: a host describes a Java object's class (its getters and public
//! methods, with their Java parameter types) as a [`Bean`], and the module does what the wrapper does with it:
//!
//! - [`BeanModel`] is `StringModel`: the object's `toString()` as a string, and a hash of its JavaBeans properties
//!   (read through their getters) and its methods.
//! - A method is a [`SimpleMethodModel`], or an [`OverloadedMethodsModel`] when the class has several methods of that
//!   name; both are also sequences (`obj.m[i]` calls `obj.m(i)`). Calling one unwraps the arguments to the Java
//!   parameter types as `BeansWrapper.tryUnwrapTo` does before 2.3.21 ([`try_unwrap_to`]), picks the overload with
//!   the pre-2.3.21 rules (`OverloadedMethods` with `bugfixed == false`: unwrapping hints widened to common
//!   supertypes, `ArgumentTypes.getMostSpecific` over the classes of the unwrapped values, `coerceBigDecimals`),
//!   packs varargs, and wraps the result back ([`wrap`]).
//! - [`wrap`] is `DefaultObjectWrapper.wrap` at 2.3.0: collections and arrays are copied into `SimpleSequence`s, a
//!   `Map` into a `SimpleHash` ([`JavaMapHash`], which also finds `Character` keys by one-character strings), an
//!   `Iterator` into a `SimpleCollection` that can be listed only once ([`IteratorCollection`]).
//! - [`new_instance`] is `BeansWrapper.newInstance`, for `?new` on a class with (possibly overloaded) constructors.
//!
//! Java classes are [`JClass`], with the hierarchy JDK 21 gives them (what `isAssignableFrom` and the common supertype
//! of unwrapping hints see); unwrapped values are [`JavaValue`]s.
//!
//! Not ported: the 2.3.21+ ("bugfixed") overload resolution and its type flags, `TemplateModel.NOTHING` for `void`
//! methods, the `Object` methods and the `class` property every Java object has, exposure levels, and the order of the
//! methods `Class.getMethods()` returns (members are kept in declaration order, or in the order [`Bean::sort_methods`]
//! gives, as a `MethodSorter` does). A key that is neither a property nor a method goes to the bean's `get(String)`
//! (or `get(Object)`) method, as `BeanModel.invokeGenericGet` does.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use num_bigint::BigInt;
use num_traits::Zero;

use crate::lexer::jquote;
use crate::model::*;
use crate::number::{BigDecimal, Number, java_d2i, java_d2l};

/// A Java class, as far as argument unwrapping and overload resolution look at it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum JClass {
    PrimBoolean,
    PrimByte,
    PrimShort,
    PrimChar,
    PrimInt,
    PrimLong,
    PrimFloat,
    PrimDouble,
    Boolean,
    Byte,
    Short,
    Character,
    Integer,
    Long,
    Float,
    Double,
    Number,
    BigDecimal,
    BigInteger,
    Object,
    String,
    CharSequence,
    Serializable,
    Comparable,
    Cloneable,
    Constable,
    ConstantDesc,
    Iterable,
    Collection,
    SequencedCollection,
    List,
    Set,
    Map,
    Iterator,
    Date,
    SqlDate,
    SqlTime,
    SqlTimestamp,
    /// `java.io.File`.
    File,
    /// `freemarker.ext.beans.HashAdapter` (a `TemplateHashModel` unwrapped to a `Map`).
    HashAdapter,
    /// `freemarker.ext.beans.SequenceAdapter` (a `TemplateSequenceModel` unwrapped to a `List`).
    SequenceAdapter,
    /// `freemarker.ext.beans.SetAdapter` (a `TemplateCollectionModel` unwrapped to a `Set`).
    SetAdapter,
    /// `freemarker.ext.beans.CollectionAdapter`.
    CollectionAdapter,
    /// `freemarker.template.TemplateModel`: a model passed to a method as it is.
    TemplateModel,
    /// The class of a template model passed as it is, by its name: a `TemplateModel`, and `Serializable` if
    /// FreeMarker's class is ([`model_class_is_serializable`]).
    ModelClass(String),
    /// A host class (a bean's), by its name: a direct subclass of `Object` implementing no interface.
    Host(String),
    /// A host class or interface declared with its supertypes ([`JClass::host_with`], [`JClass::host_interface`]),
    /// for hierarchies the common supertype of unwrapping hints and overload specificity look at.
    Declared {
        name: String,
        interface: bool,
        superclass: Option<Box<JClass>>,
        interfaces: Vec<JClass>,
    },
    Array(Box<JClass>),
}

impl JClass {
    pub fn array_of(component: JClass) -> JClass {
        JClass::Array(Box::new(component))
    }

    /// A host class extending `superclass` (`Object` if `None`) and implementing `interfaces` directly.
    pub fn host_with(name: impl Into<String>, superclass: Option<JClass>, interfaces: Vec<JClass>) -> JClass {
        JClass::Declared { name: name.into(), interface: false, superclass: superclass.map(Box::new), interfaces }
    }

    /// A host interface extending `interfaces`.
    pub fn host_interface(name: impl Into<String>, interfaces: Vec<JClass>) -> JClass {
        JClass::Declared { name: name.into(), interface: true, superclass: None, interfaces }
    }

    /// `Class.getName()` (arrays as their component type followed by `[]`).
    pub fn name(&self) -> String {
        use JClass::*;
        let n = match self {
            PrimBoolean => "boolean",
            PrimByte => "byte",
            PrimShort => "short",
            PrimChar => "char",
            PrimInt => "int",
            PrimLong => "long",
            PrimFloat => "float",
            PrimDouble => "double",
            Boolean => "java.lang.Boolean",
            Byte => "java.lang.Byte",
            Short => "java.lang.Short",
            Character => "java.lang.Character",
            Integer => "java.lang.Integer",
            Long => "java.lang.Long",
            Float => "java.lang.Float",
            Double => "java.lang.Double",
            Number => "java.lang.Number",
            BigDecimal => "java.math.BigDecimal",
            BigInteger => "java.math.BigInteger",
            Object => "java.lang.Object",
            String => "java.lang.String",
            CharSequence => "java.lang.CharSequence",
            Serializable => "java.io.Serializable",
            Comparable => "java.lang.Comparable",
            Cloneable => "java.lang.Cloneable",
            Constable => "java.lang.constant.Constable",
            ConstantDesc => "java.lang.constant.ConstantDesc",
            Iterable => "java.lang.Iterable",
            Collection => "java.util.Collection",
            SequencedCollection => "java.util.SequencedCollection",
            List => "java.util.List",
            Set => "java.util.Set",
            Map => "java.util.Map",
            Iterator => "java.util.Iterator",
            Date => "java.util.Date",
            SqlDate => "java.sql.Date",
            SqlTime => "java.sql.Time",
            SqlTimestamp => "java.sql.Timestamp",
            File => "java.io.File",
            HashAdapter => "freemarker.ext.beans.HashAdapter",
            SequenceAdapter => "freemarker.ext.beans.SequenceAdapter",
            SetAdapter => "freemarker.ext.beans.SetAdapter",
            CollectionAdapter => "freemarker.ext.beans.CollectionAdapter",
            TemplateModel => "freemarker.template.TemplateModel",
            Host(n) | ModelClass(n) | Declared { name: n, .. } => return n.clone(),
            Array(c) => return format!("{}[]", c.name()),
        };
        n.to_string()
    }

    /// `ClassUtil.getShortClassName(class)`.
    pub fn short_name(&self) -> String {
        if let JClass::Array(c) = self {
            return format!("{}[]", c.short_name());
        }
        let n = self.name();
        match n.strip_prefix("java.lang.").or_else(|| n.strip_prefix("java.util.")) {
            Some(rest) => rest.to_string(),
            None => n,
        }
    }

    pub fn is_primitive(&self) -> bool {
        use JClass::*;
        matches!(self, PrimBoolean | PrimByte | PrimShort | PrimChar | PrimInt | PrimLong | PrimFloat | PrimDouble)
    }

    pub fn is_interface(&self) -> bool {
        use JClass::*;
        if let Declared { interface, .. } = self {
            return *interface;
        }
        matches!(
            self,
            CharSequence
                | Serializable
                | Comparable
                | Cloneable
                | Constable
                | ConstantDesc
                | Iterable
                | Collection
                | SequencedCollection
                | List
                | Set
                | Map
                | Iterator
                | TemplateModel
        )
    }

    /// `Class.getSuperclass()` (JDK 21).
    pub fn superclass(&self) -> Option<JClass> {
        use JClass::*;
        if self.is_primitive() || self.is_interface() || *self == Object {
            return None;
        }
        Some(match self {
            Byte | Short | Integer | Long | Float | Double | BigDecimal | BigInteger => Number,
            SqlDate | SqlTime | SqlTimestamp => Date,
            SetAdapter => CollectionAdapter,
            Declared { superclass: Some(s), .. } => (**s).clone(),
            _ => Object,
        })
    }

    /// `Class.getInterfaces()` (JDK 21).
    pub fn interfaces(&self) -> Vec<JClass> {
        use JClass::*;
        match self {
            Boolean | Character => vec![Serializable, Comparable, Constable],
            Number => vec![Serializable],
            Byte | Short => vec![Comparable, Constable],
            Integer | Long | Float | Double => vec![Comparable, Constable, ConstantDesc],
            BigDecimal | BigInteger => vec![Comparable],
            String => vec![Serializable, Comparable, CharSequence, Constable, ConstantDesc],
            Date => vec![Serializable, Cloneable, Comparable],
            File => vec![Serializable, Comparable],
            Collection => vec![Iterable],
            SequencedCollection => vec![Collection],
            List => vec![SequencedCollection],
            Set => vec![Collection],
            HashAdapter => vec![Map, TemplateModel],
            SequenceAdapter => vec![List, TemplateModel],
            CollectionAdapter => vec![Collection, TemplateModel],
            SetAdapter => vec![Set],
            ModelClass(n) if model_class_is_serializable(n) => vec![TemplateModel, Serializable],
            ModelClass(_) => vec![TemplateModel],
            Array(_) => vec![Cloneable, Serializable],
            Declared { interfaces, .. } => interfaces.clone(),
            _ => vec![],
        }
    }

    /// `Class.isAssignableFrom`.
    pub fn is_assignable_from(&self, other: &JClass) -> bool {
        if self == other {
            return true;
        }
        if self.is_primitive() || other.is_primitive() {
            return false;
        }
        if *self == JClass::Object {
            return true;
        }
        if let (JClass::Array(a), JClass::Array(b)) = (self, other) {
            return !a.is_primitive() && !b.is_primitive() && a.is_assignable_from(b);
        }
        other.superclass().is_some_and(|s| self.is_assignable_from(&s))
            || other.interfaces().iter().any(|i| self.is_assignable_from(i))
    }

    /// `ClassUtil.isNumerical`.
    pub fn is_numerical(&self) -> bool {
        JClass::Number.is_assignable_from(self)
            || (self.is_primitive() && !matches!(self, JClass::PrimBoolean | JClass::PrimChar))
    }

    fn component(&self) -> Option<&JClass> {
        match self {
            JClass::Array(c) => Some(c),
            _ => None,
        }
    }
}

/// A Java value: what a template model unwraps to, and what a Java method takes and returns.
#[derive(Clone)]
pub enum JavaValue {
    Null,
    Boolean(bool),
    /// A `char` / `Character` (a UTF-16 code unit).
    Char(u16),
    Number(Number),
    String(String),
    Date(i64, DateClass),
    /// An array of the given component type.
    Array(JClass, Vec<JavaValue>),
    /// `HashAdapter`: a hash model as a `Map`.
    HashAdapter(Model),
    /// `SequenceAdapter`: a sequence model as a `List`.
    SequenceAdapter(Model),
    /// `SetAdapter`: a collection model as a `Set`.
    SetAdapter(Model),
    /// `CollectionAdapter`: a collection model as a `Collection`.
    CollectionAdapter(Model),
    /// A `java.util.List` (or another non-`Set` collection) a method returns.
    List(Vec<JavaValue>),
    /// A `java.util.Set`, in its iteration order.
    Set(Vec<JavaValue>),
    /// A `java.util.Map`, its entries in iteration order. `sorted` for a `SortedMap`.
    Map {
        entries: Vec<(JavaValue, JavaValue)>,
        sorted: bool,
    },
    /// A `java.util.Iterator` over these items.
    Iterator(Vec<JavaValue>),
    /// A template model, passed to or returned by a method as it is.
    Model(Model),
    /// A host object described as a bean.
    Bean(Rc<Bean>),
}

impl JavaValue {
    /// `arg.getClass()`, `Object` for `null` (`ArgumentTypes` before 2.3.21).
    pub fn class(&self) -> JClass {
        match self {
            JavaValue::Null => JClass::Object,
            JavaValue::Boolean(_) => JClass::Boolean,
            JavaValue::Char(_) => JClass::Character,
            JavaValue::Number(n) => number_class(n),
            JavaValue::String(_) => JClass::String,
            JavaValue::Date(_, c) => match c {
                DateClass::UtilDate => JClass::Date,
                DateClass::SqlDate => JClass::SqlDate,
                DateClass::SqlTime => JClass::SqlTime,
                DateClass::SqlTimestamp => JClass::SqlTimestamp,
            },
            JavaValue::Array(c, _) => JClass::array_of(c.clone()),
            JavaValue::HashAdapter(_) => JClass::HashAdapter,
            JavaValue::SequenceAdapter(_) => JClass::SequenceAdapter,
            JavaValue::SetAdapter(_) => JClass::SetAdapter,
            JavaValue::CollectionAdapter(_) => JClass::CollectionAdapter,
            JavaValue::List(_) => JClass::Host("java.util.ArrayList".into()),
            JavaValue::Set(_) => JClass::Host("java.util.LinkedHashSet".into()),
            JavaValue::Map { .. } => JClass::Host("java.util.LinkedHashMap".into()),
            JavaValue::Iterator(_) => JClass::Host("java.util.Iterator".into()),
            JavaValue::Model(m) => JClass::ModelClass(m.class_name().to_string()),
            JavaValue::Bean(b) => match b.class.as_str() {
                "java.io.File" => JClass::File,
                _ => JClass::Host(b.class.clone()),
            },
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, JavaValue::Null)
    }

    pub fn as_number(&self) -> Option<&Number> {
        match self {
            JavaValue::Number(n) => Some(n),
            _ => None,
        }
    }

    /// The items of an array or a collection (`SequenceAdapter` items unwrapped as `BeansWrapper.unwrap` does).
    pub fn items(&self) -> ModelResult<Option<Vec<JavaValue>>> {
        Ok(Some(match self {
            JavaValue::Array(_, v) | JavaValue::List(v) | JavaValue::Set(v) => v.clone(),
            JavaValue::SequenceAdapter(m) => {
                let seq = m.as_sequence().unwrap();
                let mut v = Vec::new();
                for i in 0..seq.size()? {
                    v.push(unwrap(seq.get(i)?.as_ref())?);
                }
                v
            }
            JavaValue::SetAdapter(m) | JavaValue::CollectionAdapter(m) => {
                let mut v = Vec::new();
                for item in m.as_collection().unwrap().items()? {
                    v.push(unwrap(item.as_ref())?);
                }
                v
            }
            _ => return Ok(None),
        }))
    }

    /// The entries of a map (a `HashAdapter`'s keys and values unwrapped as `BeansWrapper.unwrap` does).
    pub fn entries(&self) -> ModelResult<Option<Vec<(JavaValue, JavaValue)>>> {
        Ok(Some(match self {
            JavaValue::Map { entries, .. } => entries.clone(),
            JavaValue::HashAdapter(m) => {
                let h = m.as_hash().unwrap();
                let Some(keys) = h.keys() else {
                    return Err(ModelError::new(
                        "Operation supported only on TemplateHashModelEx. freemarker.ext.beans.HashAdapter is not \
                         backed by one.",
                    ));
                };
                let mut v = Vec::new();
                for k in keys? {
                    let key = unwrap(Some(&k))?;
                    let ks = match &key {
                        JavaValue::String(s) => s.clone(),
                        other => java_to_string(other)?,
                    };
                    v.push((key, unwrap(h.get(&ks)?.as_ref())?));
                }
                v
            }
            _ => return Ok(None),
        }))
    }
}

fn number_class(n: &Number) -> JClass {
    match n {
        Number::Byte(_) => JClass::Byte,
        Number::Short(_) => JClass::Short,
        Number::Int(_) => JClass::Integer,
        Number::Long(_) => JClass::Long,
        Number::Float(_) => JClass::Float,
        Number::Double(_) => JClass::Double,
        Number::BigInteger(_) => JClass::BigInteger,
        Number::BigDecimal(_) => JClass::BigDecimal,
    }
}

/// `String.valueOf(value)`.
pub fn java_to_string(v: &JavaValue) -> ModelResult<String> {
    Ok(match v {
        JavaValue::Null => "null".into(),
        JavaValue::Boolean(b) => b.to_string(),
        JavaValue::Char(c) => String::from_utf16_lossy(&[*c]),
        JavaValue::Number(n) => n.to_java_string(),
        JavaValue::String(s) => s.clone(),
        JavaValue::Bean(b) => b.to_string.clone(),
        other => {
            if let Some(items) = other.items()? {
                // AbstractCollection.toString
                let parts: Vec<String> = items.iter().map(java_to_string).collect::<ModelResult<_>>()?;
                format!("[{}]", parts.join(", "))
            } else if let Some(entries) = other.entries()? {
                // AbstractMap.toString
                let mut parts = Vec::new();
                for (k, v) in &entries {
                    parts.push(format!("{}={}", java_to_string(k)?, java_to_string(v)?));
                }
                format!("{{{}}}", parts.join(", "))
            } else {
                return Err(ModelError::new(format!(
                    "The toString() of a {} is not supported by freemarker-rs yet.",
                    other.class().name()
                )));
            }
        }
    })
}

// ---------------------------------------------------------------------------------------------------------------
// Numbers

fn int_value(n: &Number) -> i32 {
    match n {
        Number::Byte(v) => *v as i32,
        Number::Short(v) => *v as i32,
        Number::Int(v) => *v,
        Number::Long(v) => *v as i32,
        Number::Float(v) => java_d2i(*v as f64),
        Number::Double(v) => java_d2i(*v),
        Number::BigInteger(_) | Number::BigDecimal(_) => long_value(n) as i32,
    }
}

fn long_value(n: &Number) -> i64 {
    match n {
        Number::Float(v) => java_d2l(*v as f64),
        Number::Double(v) => java_d2l(*v),
        Number::BigDecimal(b) => b.to_i64_wrapping(),
        Number::BigInteger(b) => BigDecimal::new(b.clone(), 0).to_i64_wrapping(),
        _ => n.to_i64(),
    }
}

fn double_value(n: &Number) -> f64 {
    n.to_f64()
}

fn float_value(n: &Number) -> f32 {
    match n {
        Number::Float(v) => *v,
        Number::BigDecimal(b) => b.to_java_string().parse().unwrap_or(f32::NAN),
        Number::BigInteger(b) => b.to_string().parse().unwrap_or(f32::NAN),
        // (float) of the long or double value
        Number::Long(v) => *v as f32,
        _ => n.to_f64() as f32,
    }
}

/// `new BigDecimal(double)`: the exact value of the double.
fn big_decimal_of_double(d: f64) -> Option<BigDecimal> {
    if !d.is_finite() {
        return None;
    }
    if d == 0.0 {
        return Some(BigDecimal::new(BigInt::zero(), 0));
    }
    let bits = d.to_bits();
    let sign = if bits >> 63 == 0 { 1i64 } else { -1 };
    let exponent = ((bits >> 52) & 0x7ff) as i64;
    let mut mantissa = (bits & 0x000f_ffff_ffff_ffff) as i64;
    let mut exp = if exponent == 0 {
        -1074
    } else {
        mantissa |= 1 << 52;
        exponent - 1075
    };
    while mantissa & 1 == 0 {
        mantissa >>= 1;
        exp += 1;
    }
    let m = BigInt::from(sign * mantissa);
    Some(if exp >= 0 {
        BigDecimal::new(m << exp as usize, 0)
    } else {
        let five: BigInt = num_traits::pow(BigInt::from(5), (-exp) as usize);
        BigDecimal::new(m * five, (-exp) as i32)
    })
}

/// `BeansWrapper.forceUnwrappedNumberToType(n, targetType, bugfixed = false)`; `Ok(None)` is `null`.
fn force_number_to_type(n: &Number, target: &JClass) -> ModelResult<Option<Number>> {
    force_unwrapped_number_to_type(n, target, false)
}

/// `BeansWrapper.forceUnwrappedNumberToType(n, targetType, bugfixed)`: `n` converted to a numeric parameter type as
/// Java's narrowing/widening does; `Ok(None)` (`null`) if `target` is not a number type `n` converts to. Only the
/// `BigInteger` target depends on `bugfixed` (before 2.3.21 it parses `n.toString()`, so `123.75` fails with a
/// `NumberFormatException`).
pub fn force_unwrapped_number_to_type(n: &Number, target: &JClass, bugfixed: bool) -> ModelResult<Option<Number>> {
    if number_class(n) == *target {
        return Ok(Some(n.clone()));
    }
    Ok(Some(match target {
        JClass::PrimInt | JClass::Integer => Number::Int(int_value(n)),
        JClass::PrimLong | JClass::Long => Number::Long(long_value(n)),
        JClass::PrimDouble | JClass::Double => Number::Double(double_value(n)),
        JClass::BigDecimal => match n {
            Number::BigInteger(b) => Number::BigDecimal(crate::number::BigDecimal::new(b.clone(), 0)),
            Number::Long(v) => Number::BigDecimal(crate::number::BigDecimal::from_i64(*v)),
            _ => match big_decimal_of_double(double_value(n)) {
                Some(b) => Number::BigDecimal(b),
                None => {
                    return Err(ModelError::unchecked("java.lang.NumberFormatException", "Infinite or NaN"));
                }
            },
        },
        JClass::PrimFloat | JClass::Float => Number::Float(float_value(n)),
        JClass::PrimByte | JClass::Byte => Number::Byte(int_value(n) as i8),
        JClass::PrimShort | JClass::Short => Number::Short(int_value(n) as i16),
        JClass::BigInteger if bugfixed => match n {
            Number::BigDecimal(b) => Number::BigInteger(b.to_big_integer()),
            _ => Number::BigInteger(BigInt::from(long_value(n))),
        },
        JClass::BigInteger => {
            // new BigInteger(n.toString())
            let s = n.to_java_string();
            match s.parse::<BigInt>() {
                Ok(b) => Number::BigInteger(b),
                Err(_) => {
                    return Err(ModelError::unchecked(
                        "java.lang.NumberFormatException",
                        format!("For input string: {}", jquote(&s)),
                    ));
                }
            }
        }
        other => {
            if other.is_assignable_from(&number_class(n)) {
                n.clone()
            } else {
                return Ok(None);
            }
        }
    }))
}

/// `BeansWrapper.coerceBigDecimal`.
fn coerce_big_decimal(b: &BigDecimal, formal: &JClass) -> JavaValue {
    let n = Number::BigDecimal(b.clone());
    JavaValue::Number(match formal {
        JClass::PrimInt | JClass::Integer => Number::Int(int_value(&n)),
        JClass::PrimDouble | JClass::Double => Number::Double(double_value(&n)),
        JClass::PrimLong | JClass::Long => Number::Long(long_value(&n)),
        JClass::PrimFloat | JClass::Float => Number::Float(float_value(&n)),
        JClass::PrimShort | JClass::Short => Number::Short(int_value(&n) as i16),
        JClass::PrimByte | JClass::Byte => Number::Byte(int_value(&n) as i8),
        JClass::BigInteger => Number::BigInteger(b.to_big_integer()),
        _ => n,
    })
}

/// `BeansWrapper.coerceBigDecimals(formalTypes, args)`.
fn coerce_big_decimals(formal: &[JClass], args: &mut [JavaValue]) {
    for (i, arg) in args.iter_mut().enumerate() {
        let t = if i < formal.len() { &formal[i] } else { &formal[formal.len() - 1] };
        if let JavaValue::Number(Number::BigDecimal(b)) = arg {
            *arg = coerce_big_decimal(b, t);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Unwrapping

/// `BeansWrapper.unwrap(model)`: to `Object`, which never fails.
pub fn unwrap(model: Option<&Model>) -> ModelResult<JavaValue> {
    Ok(try_unwrap_to(model, &JClass::Object)?.unwrap_or(JavaValue::Null))
}

/// `BeansWrapper.tryUnwrapTo(model, targetClass)` before 2.3.21; `Ok(None)` is `CANT_UNWRAP_TO_TARGET_CLASS`.
pub fn try_unwrap_to(model: Option<&Model>, target: &JClass) -> ModelResult<Option<JavaValue>> {
    let Some(model) = model else { return Ok(Some(JavaValue::Null)) };
    // AdapterTemplateModel, then WrapperTemplateModel: the wrapped object, or a number it converts to.
    for wrapped in [model.adapted_object(target), model.wrapped_object()].into_iter().flatten() {
        if *target == JClass::Object || (!wrapped.is_null() && target.is_assignable_from(&wrapped.class())) {
            return Ok(Some(wrapped));
        }
        if let (JavaValue::Number(n), true) = (&wrapped, *target != JClass::Object && target.is_numerical()) {
            if let Some(n) = force_number_to_type(n, target)? {
                return Ok(Some(JavaValue::Number(n)));
            }
        }
    }
    if *target != JClass::Object {
        if *target == JClass::String {
            if let Some(s) = model.as_scalar() {
                return Ok(Some(s.get_as_string()?.map(JavaValue::String).unwrap_or(JavaValue::Null)));
            }
            return Ok(None);
        }
        if target.is_numerical() {
            if let Some(n) = model.as_number() {
                if let Some(n) = force_number_to_type(&n.get_as_number()?, target)? {
                    return Ok(Some(JavaValue::Number(n)));
                }
            }
        }
        if matches!(target, JClass::PrimBoolean | JClass::Boolean) {
            if let Some(b) = model.as_boolean() {
                return Ok(Some(JavaValue::Boolean(b.get_as_boolean()?)));
            }
            return Ok(None);
        }
        if *target == JClass::Map && model.as_hash().is_some() {
            return Ok(Some(JavaValue::HashAdapter(model.clone())));
        }
        if *target == JClass::List && model.as_sequence().is_some() {
            return Ok(Some(JavaValue::SequenceAdapter(model.clone())));
        }
        if *target == JClass::Set && model.as_collection().is_some() {
            return Ok(Some(JavaValue::SetAdapter(model.clone())));
        }
        if matches!(target, JClass::Collection | JClass::Iterable) {
            if model.as_collection().is_some() {
                return Ok(Some(JavaValue::CollectionAdapter(model.clone())));
            }
            if model.as_sequence().is_some() {
                return Ok(Some(JavaValue::SequenceAdapter(model.clone())));
            }
        }
        if let Some(component) = target.component() {
            if model.as_sequence().is_some() {
                return unwrap_sequence_to_array(model, component, true);
            }
            return Ok(None);
        }
        if matches!(target, JClass::PrimChar | JClass::Character) {
            if let Some(s) = model.as_scalar() {
                let units: Vec<u16> = s.get_as_string()?.unwrap_or_default().encode_utf16().collect();
                if units.len() == 1 {
                    return Ok(Some(JavaValue::Char(units[0])));
                }
            }
            return Ok(None);
        }
        if JClass::Date.is_assignable_from(target) {
            if let Some(d) = model.as_date() {
                let v = JavaValue::Date(d.get_as_millis()?, d.date_class());
                if target.is_assignable_from(&v.class()) {
                    return Ok(Some(v));
                }
            }
        }
    }
    if let Some(n) = model.as_number() {
        let n = n.get_as_number()?;
        if target.is_assignable_from(&number_class(&n)) {
            return Ok(Some(JavaValue::Number(n)));
        }
    }
    if let Some(d) = model.as_date() {
        let v = JavaValue::Date(d.get_as_millis()?, d.date_class());
        if target.is_assignable_from(&v.class()) {
            return Ok(Some(v));
        }
    }
    if target.is_assignable_from(&JClass::String) {
        if let Some(s) = model.as_scalar() {
            return Ok(Some(s.get_as_string()?.map(JavaValue::String).unwrap_or(JavaValue::Null)));
        }
    }
    if target.is_assignable_from(&JClass::Boolean) {
        if let Some(b) = model.as_boolean() {
            return Ok(Some(JavaValue::Boolean(b.get_as_boolean()?)));
        }
    }
    if model.as_hash().is_some() && target.is_assignable_from(&JClass::HashAdapter) {
        return Ok(Some(JavaValue::HashAdapter(model.clone())));
    }
    if model.as_sequence().is_some() && target.is_assignable_from(&JClass::SequenceAdapter) {
        return Ok(Some(JavaValue::SequenceAdapter(model.clone())));
    }
    if model.as_collection().is_some() && target.is_assignable_from(&JClass::SetAdapter) {
        return Ok(Some(JavaValue::SetAdapter(model.clone())));
    }
    // Last ditch effort: the model itself may be an instance of the target type (always for Object).
    if target.is_assignable_from(&JClass::ModelClass(model.class_name().to_string())) {
        return Ok(Some(JavaValue::Model(model.clone())));
    }
    Ok(None)
}

/// Whether FreeMarker's template model class of this name implements `java.io.Serializable` (the classes this port
/// has whose 2.3.32 declaration says so: `SimpleScalar`, `SimpleSequence`, `RangeModel`, ...).
pub fn model_class_is_serializable(class: &str) -> bool {
    const SERIALIZABLE: &[&str] = &[
        "freemarker.template.SimpleScalar",
        "freemarker.template.SimpleNumber",
        "freemarker.template.SimpleHash",
        "freemarker.template.SimpleSequence",
        "freemarker.template.SimpleCollection",
        "freemarker.template.TrueTemplateBooleanModel",
        "freemarker.template.FalseTemplateBooleanModel",
        "freemarker.template.DefaultListAdapter",
        "freemarker.template.DefaultMapAdapter",
        "freemarker.template.DefaultNonListCollectionAdapter",
        "freemarker.template.DefaultIteratorAdapter",
        "freemarker.template.DefaultIterableAdapter",
        "freemarker.template.DefaultEnumerationAdapter",
        "freemarker.core.CollectionAndSequence",
        "freemarker.core.BoundedRangeModel",
        "freemarker.core.ListableRightUnboundedRangeModel",
        "freemarker.core.NonListableRightUnboundedRangeModel",
    ];
    SERIALIZABLE.contains(&class)
        || class.starts_with("freemarker.template.DefaultArrayAdapter$")
        || (class.starts_with("freemarker.template.utility.Constants$Empty") && class.ends_with("Model"))
}

/// `BeansWrapper.unwrapSequenceToArray`.
fn unwrap_sequence_to_array(model: &Model, component: &JClass, try_only: bool) -> ModelResult<Option<JavaValue>> {
    let seq = model.as_sequence().unwrap();
    let mut items = Vec::new();
    for i in 0..seq.size()? {
        let item = seq.get(i)?;
        match try_unwrap_to(item.as_ref(), component)? {
            Some(v) => {
                if v.is_null() && component.is_primitive() {
                    // Array.set(primitiveArray, i, null)
                    return Err(ModelError::unchecked("java.lang.IllegalArgumentException", ""));
                }
                items.push(v)
            }
            None if try_only => return Ok(None),
            None => {
                return Err(ModelError::core(format!(
                    "Failed to convert {} object to {}: Problematic sequence item at index {i} with value type: {}",
                    ftl_type_description(Some(model.as_ref())),
                    JClass::array_of(component.clone()).short_name(),
                    ftl_type_description(item.as_deref())
                )));
            }
        }
    }
    Ok(Some(JavaValue::Array(component.clone(), items)))
}

// ---------------------------------------------------------------------------------------------------------------
// Wrapping

/// `DefaultObjectWrapper.wrap` at incompatible_improvements 2.3.0.
pub fn wrap(v: JavaValue) -> ModelResult<Option<Model>> {
    Ok(Some(match v {
        JavaValue::Null => return Ok(None),
        JavaValue::Model(m) => m,
        JavaValue::String(s) => SimpleScalar::model(s),
        JavaValue::Number(n) => SimpleNumber::model(n),
        JavaValue::Date(millis, class) => SimpleDate::wrap(millis, class),
        JavaValue::Boolean(b) => BooleanValue::model(b),
        JavaValue::Bean(b) => Rc::new(BeanModel::new(b)),
        JavaValue::Iterator(items) => Rc::new(IteratorCollection {
            items,
            listed: Cell::new(false),
            class: "freemarker.template.SimpleCollection",
        }),
        // BeansWrapper's StringModel (its toString(); Character's own methods aren't ported).
        JavaValue::Char(c) => Bean::new("java.lang.Character", String::from_utf16_lossy(&[c])).model(),
        other => {
            if let Some(items) = other.items()? {
                let mut v = Vec::with_capacity(items.len());
                for item in items {
                    v.push(wrap(item)?);
                }
                SimpleSequence::model(v)
            } else if let Some(entries) = other.entries()? {
                let sorted = matches!(other, JavaValue::Map { sorted: true, .. });
                Rc::new(JavaMapHash::new(entries, sorted))
            } else {
                unreachable!()
            }
        }
    }))
}

/// `SimpleHash` built by `DefaultObjectWrapper` 2.3.0 from a Java `Map`: the keys stay Java objects, so `get` finds a
/// `Character` key by a one-character string (unless the map is a `SortedMap`), and `#list` gets the keys as models.
pub struct JavaMapHash {
    entries: Vec<(JavaValue, JavaValue)>,
    sorted: bool,
    class: &'static str,
}

impl JavaMapHash {
    pub fn new(entries: Vec<(JavaValue, JavaValue)>, sorted: bool) -> JavaMapHash {
        JavaMapHash { entries, sorted, class: "freemarker.template.SimpleHash" }
    }

    /// The same map behind another model class (for a host's own map adapters that answer as `SimpleHash` does).
    pub fn with_class(entries: Vec<(JavaValue, JavaValue)>, sorted: bool, class: &'static str) -> JavaMapHash {
        JavaMapHash { entries, sorted, class }
    }

    fn find(&self, key: &JavaValue) -> Option<&JavaValue> {
        self.entries.iter().find(|(k, _)| java_equals(k, key)).map(|(_, v)| v)
    }
}

/// `Object.equals` between keys of the kinds a map built here holds.
fn java_equals(a: &JavaValue, b: &JavaValue) -> bool {
    match (a, b) {
        (JavaValue::Null, JavaValue::Null) => true,
        (JavaValue::String(x), JavaValue::String(y)) => x == y,
        (JavaValue::Char(x), JavaValue::Char(y)) => x == y,
        (JavaValue::Boolean(x), JavaValue::Boolean(y)) => x == y,
        (JavaValue::Number(x), JavaValue::Number(y)) => {
            number_class(x) == number_class(y) && x.to_java_string() == y.to_java_string()
        }
        _ => false,
    }
}

impl TemplateModel for JavaMapHash {
    fn class_name(&self) -> &str {
        self.class
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
}

impl HashModel for JavaMapHash {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        let skey = JavaValue::String(key.to_string());
        // A SortedMap (TreeMap) compares the String key with its own keys: a ClassCastException unless they are
        // Strings too (its keys are mutually comparable, so all of one class; an empty one compares nothing).
        if self.sorted && self.entries.first().is_some_and(|(k, _)| !matches!(k, JavaValue::String(_))) {
            return Err(ModelError::new(format!(
                "ClassCastException while getting Map entry with String key {}",
                jquote(key)
            )));
        }
        let mut result = self.find(&skey).filter(|v| !v.is_null());
        if result.is_none() {
            let units: Vec<u16> = key.encode_utf16().collect();
            let mut found = false;
            if units.len() == 1 && !self.sorted {
                let ckey = JavaValue::Char(units[0]);
                if let Some(v) = self.find(&ckey) {
                    result = Some(v);
                    found = true;
                }
            }
            if !found && self.find(&skey).is_none() {
                return Ok(None);
            }
        }
        match result {
            Some(v) => wrap(v.clone()),
            None => Ok(None),
        }
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(self.entries.is_empty())
    }
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        let mut out = Vec::new();
        for (k, _) in &self.entries {
            match wrap(k.clone()) {
                Ok(Some(m)) => out.push(m),
                Ok(None) => {
                    return Some(Err(ModelError::new(
                        "?keys of a map with a null key is not supported by freemarker-rs yet.",
                    )));
                }
                Err(e) => return Some(Err(e)),
            }
        }
        Some(Ok(out))
    }
    /// `SimpleHash.keys()` over the Java map's key set: a `null` key stays `null`.
    fn nullable_keys(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        Some(self.entries.iter().map(|(k, _)| wrap(k.clone())).collect())
    }
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        Some(self.entries.iter().map(|(_, v)| wrap(v.clone())).collect())
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(self.entries.len()))
    }
    fn key_value_pairs(&self) -> Option<ModelResult<Vec<(Option<Model>, Option<Model>)>>> {
        Some(self.entries.iter().map(|(k, v)| Ok((wrap(k.clone())?, wrap(v.clone())?))).collect())
    }
}

/// `SimpleCollection` over a `java.util.Iterator`: it can be listed only once. `DefaultIteratorAdapter` (what
/// `DefaultObjectWrapper` makes of an `Iterator` from 2.3.22) behaves the same ([`IteratorCollection::adapt`]).
pub struct IteratorCollection {
    items: Vec<JavaValue>,
    listed: Cell<bool>,
    class: &'static str,
}

impl IteratorCollection {
    /// `DefaultIteratorAdapter.adapt(iterator, wrapper)`: an iterator over these items.
    pub fn adapt(items: Vec<JavaValue>) -> Model {
        Rc::new(IteratorCollection {
            items,
            listed: Cell::new(false),
            class: "freemarker.template.DefaultIteratorAdapter",
        })
    }
}

impl TemplateModel for IteratorCollection {
    fn class_name(&self) -> &str {
        self.class
    }
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        Some(self)
    }
}

impl IteratorCollection {
    /// `SimpleTemplateModelIterator.checkIteratorOwned`.
    fn check_iterator_owned(&self) -> ModelResult<()> {
        if self.listed.get() {
            return Err(ModelError::new(
                "This collection value wraps a java.util.Iterator, thus it can be listed only once.",
            ));
        }
        Ok(())
    }
}

impl CollectionModel for IteratorCollection {
    /// Listing takes the iterator over (`next()` sets `iteratorOwned`).
    fn items(&self) -> ModelResult<Vec<Option<Model>>> {
        self.check_iterator_owned()?;
        self.listed.set(true);
        self.items.iter().map(|v| wrap(v.clone())).collect()
    }
    /// `hasNext()` checks that no other iterator owns the Java iterator, but doesn't take it over.
    fn has_no_next(&self) -> ModelResult<bool> {
        self.check_iterator_owned()?;
        Ok(self.items.is_empty())
    }
}

/// `freemarker.template.DefaultIterableAdapter`: a `java.lang.Iterable` as a `TemplateCollectionModel` (not
/// `TemplateCollectionModelEx`, nor a sequence), listable any number of times.
pub struct DefaultIterableAdapter {
    items: Vec<JavaValue>,
}

impl DefaultIterableAdapter {
    /// `DefaultIterableAdapter.adapt(iterable, wrapper)`: the iterable's items in iteration order.
    pub fn adapt(items: Vec<JavaValue>) -> Model {
        Rc::new(DefaultIterableAdapter { items })
    }
}

impl TemplateModel for DefaultIterableAdapter {
    fn class_name(&self) -> &str {
        "freemarker.template.DefaultIterableAdapter"
    }
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        Some(self)
    }
}

impl CollectionModel for DefaultIterableAdapter {
    fn items(&self) -> ModelResult<Vec<Option<Model>>> {
        self.items.iter().map(|v| wrap(v.clone())).collect()
    }
}

/// `freemarker.template.DefaultNonListCollectionAdapter`: a `java.util.Collection` that is not a `List` (a `Set`) as
/// a `TemplateCollectionModelEx`, which is what `DefaultObjectWrapper` makes of one from 2.3.22 when
/// `forceLegacyNonListCollections` is off.
pub struct DefaultNonListCollectionAdapter {
    items: Vec<JavaValue>,
}

impl DefaultNonListCollectionAdapter {
    /// `DefaultNonListCollectionAdapter.adapt(collection, wrapper)`: the collection's items in iteration order.
    pub fn adapt(items: Vec<JavaValue>) -> Model {
        Rc::new(DefaultNonListCollectionAdapter { items })
    }
}

impl TemplateModel for DefaultNonListCollectionAdapter {
    fn class_name(&self) -> &str {
        "freemarker.template.DefaultNonListCollectionAdapter"
    }
    fn as_collection(&self) -> Option<&dyn CollectionModel> {
        Some(self)
    }
}

impl CollectionModel for DefaultNonListCollectionAdapter {
    fn items(&self) -> ModelResult<Vec<Option<Model>>> {
        self.items.iter().map(|v| wrap(v.clone())).collect()
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(self.items.len()))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Members

/// A Java method's or constructor's body: the arguments unwrapped to its parameter types (a varargs parameter as an
/// [`JavaValue::Array`]), its return value.
pub type MethodBody = Rc<dyn Fn(&[JavaValue]) -> ModelResult<JavaValue>>;

/// The object a method is called on, as error messages show it.
#[derive(Clone)]
pub struct Owner {
    pub class: String,
    pub to_string: String,
}

/// A public method or constructor of a Java class.
#[derive(Clone)]
pub struct JavaMethod {
    /// The method name; for a constructor, the class name.
    pub name: String,
    pub declaring_class: String,
    pub params: Vec<JClass>,
    pub varargs: bool,
    /// The return type; `None` for a constructor.
    pub returns: Option<JClass>,
    pub is_static: bool,
    pub is_constructor: bool,
    pub body: MethodBody,
}

impl JavaMethod {
    /// `_MethodUtil.toString(member)`: `[static ]DeclaringClass.name(ParamType, ...)`, short class names, the
    /// varargs parameter as `Type...`.
    pub fn declaration(&self) -> String {
        let mut sb = String::new();
        if self.is_static {
            sb.push_str("static ");
        }
        sb.push_str(&JClass::Host(self.declaring_class.clone()).short_name());
        sb.push('.');
        sb.push_str(&self.name);
        sb.push('(');
        for (i, p) in self.params.iter().enumerate() {
            if i != 0 {
                sb.push_str(", ");
            }
            let decl = p.short_name();
            if i == self.params.len() - 1 && self.varargs && decl.ends_with("[]") {
                sb.push_str(&decl[..decl.len() - 2]);
                sb.push_str("...");
            } else {
                sb.push_str(&decl);
            }
        }
        sb.push(')');
        sb
    }

    /// `Method.toString()` / `Constructor.toString()` of a public member.
    pub fn to_java_string(&self) -> String {
        let mut sb = String::from("public ");
        if self.is_static {
            sb.push_str("static ");
        }
        if let Some(r) = &self.returns {
            sb.push_str(&r.name());
            sb.push(' ');
        }
        sb.push_str(&self.declaring_class);
        if !self.is_constructor {
            sb.push('.');
            sb.push_str(&self.name);
        }
        let params: Vec<String> = self.params.iter().map(JClass::name).collect();
        sb.push_str(&format!("({})", params.join(",")));
        sb
    }

    /// Invokes the body (`Method.invoke`): whatever it throws comes out as
    /// `_MethodUtil.newInvocationTemplateModelException` (the thrown exception is only its cause). `owner` is the
    /// class name and `toString()` of the object the method is called on.
    fn invoke(&self, owner: Option<&Owner>, args: &[JavaValue]) -> ModelResult<JavaValue> {
        // Method.invoke unboxes an argument for a primitive parameter, widening it (a Long for a double).
        let mut args = args.to_vec();
        for (a, p) in args.iter_mut().zip(&self.params) {
            if let (JavaValue::Number(n), true) = (&*a, p.is_primitive() && p.is_numerical()) {
                if let Some(w) = force_number_to_type(n, p)? {
                    *a = JavaValue::Number(w);
                }
            }
        }
        (self.body)(&args).map_err(|_| {
            let on = match owner {
                Some(o) if !self.is_static && !self.is_constructor => {
                    format!(" when invoked on {} object {}", o.class, jquote(&o.to_string))
                }
                _ => String::new(),
            };
            ModelError::core(format!(
                "{} threw an exception{on}; see cause exception in the Java stack trace.",
                self.error_start()
            ))
        })
    }

    fn kind(&self) -> &'static str {
        if self.is_constructor { "constructor " } else { "method " }
    }

    /// `_MethodUtil.invocationErrorMessageStart`.
    fn error_start(&self) -> String {
        format!("Java {}{}", self.kind(), jquote(&self.declaration()))
    }

    /// `SimpleMethod.unwrapArguments`.
    fn unwrap_arguments(&self, args: &[Option<Model>]) -> ModelResult<Vec<JavaValue>> {
        let types_len = self.params.len();
        if self.varargs {
            if types_len - 1 > args.len() {
                return Err(ModelError::core(format!(
                    "{} takes at least {} {}, but {} was given.",
                    self.error_start(),
                    types_len - 1,
                    if types_len - 1 == 1 { "argument" } else { "arguments" },
                    args.len()
                )));
            }
        } else if types_len != args.len() {
            return Err(ModelError::core(format!(
                "{} takes {} {}, but {} was given.",
                self.error_start(),
                types_len,
                if types_len == 1 { "argument" } else { "arguments" },
                args.len()
            )));
        }
        let normal = if self.varargs { types_len - 1 } else { types_len };
        let mut out = Vec::with_capacity(types_len);
        for (i, t) in self.params[..normal].iter().enumerate() {
            out.push(self.unwrap_argument(i, args[i].as_ref(), t)?);
        }
        if self.varargs {
            let vararg_type = &self.params[types_len - 1];
            let item_type = vararg_type.component().expect("varargs parameter is an array").clone();
            let rest = &args[normal..];
            if rest.is_empty() {
                out.push(JavaValue::Array(item_type, Vec::new()));
            } else {
                let whole = if rest.len() == 1 { try_unwrap_to(rest[0].as_ref(), vararg_type)? } else { None };
                match whole {
                    Some(v) => out.push(v),
                    None => {
                        let mut items = Vec::with_capacity(rest.len());
                        for (j, a) in rest.iter().enumerate() {
                            items.push(self.unwrap_argument(normal + j, a.as_ref(), &item_type)?);
                        }
                        out.push(JavaValue::Array(item_type, items));
                    }
                }
            }
        }
        Ok(out)
    }

    fn unwrap_argument(&self, idx: usize, arg: Option<&Model>, t: &JClass) -> ModelResult<JavaValue> {
        let Some(v) = try_unwrap_to(arg, t)? else {
            let mut msg = format!(
                "{} couldn't be called: Can't convert the {} argument's value to the target Java type, {}. The type \
                 of the actual value was: {}",
                self.error_start(),
                ordinal(idx + 1),
                t.short_name(),
                ftl_type_description(arg.map(|m| m.as_ref()))
            );
            if arg.is_some_and(|m| m.as_markup().is_some()) && t.is_assignable_from(&JClass::String) {
                msg.push_str(&tips(&[MARKUP_OUTPUT_TO_STRING_TIP]));
            }
            return Err(ModelError::core(msg));
        };
        if v.is_null() && t.is_primitive() {
            return Err(ModelError::core(format!(
                "{} couldn't be called: The value of the {} argument was null, but the target Java parameter type \
                 ({}) is primitive and so can't store null.",
                self.error_start(),
                ordinal(idx + 1),
                t.short_name()
            )));
        }
        Ok(v)
    }
}

const MARKUP_OUTPUT_TO_STRING_TIP: &str = "A markup output value can be converted to markup string like \
    value?markup_string. But consider if the Java method whose argument it will be can handle markup strings properly.";

const PRE_2_3_21_TIP: &str = "You seem to use BeansWrapper with incompatibleImprovements set below 2.3.21. If you \
    think this error is unfounded, enabling 2.3.21 fixes may helps. See version history for more.";

/// `_ErrorDescriptionBuilder`'s tips section.
fn tips(ts: &[&str]) -> String {
    if ts.is_empty() {
        return String::new();
    }
    let mut s = String::from("\n\n");
    for t in ts {
        s.push_str("----\nTip: ");
        s.push_str(t);
        s.push('\n');
    }
    s.push_str("----");
    s
}

/// `_DelayedOrdinal`.
fn ordinal(n: usize) -> String {
    let suffix = if n % 10 == 1 && n % 100 != 11 {
        "st"
    } else if n % 10 == 2 && n % 100 != 12 {
        "nd"
    } else if n % 10 == 3 && n % 100 != 13 {
        "rd"
    } else {
        "th"
    };
    format!("{n}{suffix}")
}

// ---------------------------------------------------------------------------------------------------------------
// Overloaded methods (OverloadedMethods with bugfixed == false)

/// `_MethodUtil.isMoreOrSameSpecificParameterType(specific, generic, bugfixed = false, 0) != 0`.
fn is_more_or_same_specific(specific: &JClass, generic: &JClass) -> bool {
    is_more_or_same_specific_parameter_type(specific, generic, false, 0) != 0
}

/// `_MethodUtil.isMoreOrSameSpecificParameterType(specific, generic, bugfixed, ifHigherThan)`: 0 if `specific` is not
/// more or equally specific than `generic`, else 1 (identity), 2 (a primitive and its boxing class, `bugfixed` only),
/// 3 (widening numerical conversion) or 4 (widening reference conversion); 0 also if the answer would not be higher
/// than `if_higher_than`. Overload resolution here only uses `bugfixed == false` (incompatible_improvements below
/// 2.3.21).
pub fn is_more_or_same_specific_parameter_type(
    specific: &JClass,
    generic: &JClass,
    bugfixed: bool,
    if_higher_than: i32,
) -> i32 {
    if if_higher_than >= 4 {
        return 0;
    }
    if generic.is_assignable_from(specific) {
        // Identity or widening reference conversion:
        return if generic == specific { 1 } else { 4 };
    }
    if specific.is_primitive() {
        if generic.is_primitive() {
            if if_higher_than >= 3 {
                return 0;
            }
            return if is_widening_primitive_number_conversion(specific, generic) { 3 } else { 0 };
        }
        if !bugfixed {
            return 0;
        }
        let boxed = boxing_class(specific);
        if boxed == *generic {
            2
        } else if generic.is_assignable_from(&boxed) {
            4
        } else if if_higher_than >= 3 {
            0
        } else if JClass::Number.is_assignable_from(&boxed) && JClass::Number.is_assignable_from(generic) {
            if is_widening_boxed_number_conversion(&boxed, generic) { 3 } else { 0 }
        } else {
            0
        }
    } else {
        if if_higher_than >= 3 {
            return 0;
        }
        if bugfixed
            && !generic.is_primitive()
            && JClass::Number.is_assignable_from(specific)
            && JClass::Number.is_assignable_from(generic)
        {
            if is_widening_boxed_number_conversion(specific, generic) { 3 } else { 0 }
        } else {
            0
        }
    }
}

/// `ClassUtil.primitiveClassToBoxingClass`.
fn boxing_class(c: &JClass) -> JClass {
    use JClass::*;
    match c {
        PrimBoolean => Boolean,
        PrimByte => Byte,
        PrimShort => Short,
        PrimChar => Character,
        PrimInt => Integer,
        PrimLong => Long,
        PrimFloat => Float,
        PrimDouble => Double,
        other => other.clone(),
    }
}

fn is_widening_boxed_number_conversion(source: &JClass, target: &JClass) -> bool {
    use JClass::*;
    match target {
        Short => *source == Byte,
        Integer => matches!(source, Short | Byte),
        Long => matches!(source, Integer | Short | Byte),
        Float => matches!(source, Long | Integer | Short | Byte),
        Double => matches!(source, Float | Long | Integer | Short | Byte),
        _ => false,
    }
}

fn is_widening_primitive_number_conversion(source: &JClass, target: &JClass) -> bool {
    use JClass::*;
    match target {
        PrimShort => *source == PrimByte,
        PrimInt => matches!(source, PrimShort | PrimByte),
        PrimLong => matches!(source, PrimInt | PrimShort | PrimByte),
        PrimFloat => matches!(source, PrimLong | PrimInt | PrimShort | PrimByte),
        PrimDouble => matches!(source, PrimFloat | PrimLong | PrimInt | PrimShort | PrimByte),
        _ => false,
    }
}

/// `_MethodUtil.getAssignables(c1, c2)`: the supertypes of `c1` (itself included) that `c2` is assignable to.
fn assignables(c1: &JClass, c2: &JClass, out: &mut Vec<JClass>) {
    if c1.is_assignable_from(c2) && !out.contains(c1) {
        out.push(c1.clone());
    }
    if let Some(sc) = c1.superclass() {
        assignables(&sc, c2, out);
    }
    for i in c1.interfaces() {
        assignables(&i, c2, out);
    }
}

/// `OverloadedMethodsSubset.getCommonSupertypeForUnwrappingHint(c1, c2)` with `bugfixed == false` (the pre-2.3.21
/// rules incompatible_improvements 2.3.0 uses): the hint an overloaded parameter position unwraps its argument to.
pub fn common_supertype_for_unwrapping_hint(c1: &JClass, c2: &JClass) -> JClass {
    use JClass::*;
    if c1 == c2 {
        return c1.clone();
    }
    let c2 = match c2 {
        PrimByte => Byte,
        PrimShort => Short,
        PrimChar => Character,
        PrimInt => Integer,
        PrimFloat => Float,
        PrimLong => Long,
        PrimDouble => Double,
        other => other.clone(),
    };
    let mut common = Vec::new();
    assignables(c1, &c2, &mut common);
    let mut back = Vec::new();
    assignables(&c2, c1, &mut back);
    common.retain(|c| back.contains(c));
    if common.is_empty() {
        return Object;
    }
    let mut max: Vec<JClass> = Vec::new();
    'outer: for clazz in common {
        let mut i = 0;
        while i < max.len() {
            if is_more_or_same_specific(&max[i], &clazz) {
                continue 'outer;
            }
            if is_more_or_same_specific(&clazz, &max[i]) {
                max.remove(i);
            } else {
                i += 1;
            }
        }
        max.push(clazz);
    }
    if max.len() > 1 { Object } else { max.pop().unwrap() }
}

/// Why no member was chosen (`EmptyMemberAndArguments`).
struct Empty {
    description: String,
    number_of_arguments_wrong: bool,
    unwrapped: Option<Vec<JavaValue>>,
}

impl Empty {
    fn wrong_number_of_arguments() -> Empty {
        Empty {
            description: "No compatible overloaded variation was found; wrong number of arguments.".into(),
            number_of_arguments_wrong: true,
            unwrapped: None,
        }
    }

    fn cant_unwrap(index: usize) -> Empty {
        Empty {
            description: format!(
                "No compatible overloaded variation was found; can't convert (unwrap) the {} argument to the \
                 desired Java type.",
                ordinal(index)
            ),
            number_of_arguments_wrong: false,
            unwrapped: None,
        }
    }
}

enum Selected {
    Member(usize, Vec<JavaValue>),
    Empty(Empty),
}

/// `OverloadedFixArgsMethods` / `OverloadedVarArgsMethods`.
struct Subset {
    varargs: bool,
    /// Indexes into the member list.
    members: Vec<usize>,
    hints: Vec<Option<Vec<JClass>>>,
}

impl Subset {
    fn new(varargs: bool) -> Subset {
        Subset { varargs, members: Vec::new(), hints: Vec::new() }
    }

    fn add(&mut self, idx: usize, m: &JavaMethod) {
        self.members.push(idx);
        let mut prepped = m.params.clone();
        if self.varargs {
            let last = prepped.len() - 1;
            prepped[last] = prepped[last].component().unwrap().clone();
        }
        let n = prepped.len();
        if self.hints.len() <= n {
            self.hints.resize(n + 1, None);
        }
        match &mut self.hints[n] {
            None => self.hints[n] = Some(prepped),
            Some(h) => {
                for i in 0..n {
                    h[i] = common_supertype_for_unwrapping_hint(&h[i], &prepped[i]);
                }
            }
        }
        if self.varargs {
            self.after_widening_varargs_hints(n);
        }
    }

    /// `OverloadedVarArgsMethods.afterWideningUnwrappingHints` (the hints of `param_count` being the widening types).
    fn after_widening_varargs_hints(&mut self, param_count: usize) {
        for i in (0..param_count).rev() {
            if let Some(previous) = self.hints[i].clone() {
                self.widen(param_count, &previous);
                break;
            }
        }
        if param_count + 1 < self.hints.len() {
            if let Some(longer) = self.hints[param_count + 1].clone() {
                self.widen(param_count, &longer);
            }
        }
        let param_types = self.hints[param_count].clone().unwrap();
        for i in param_count + 1..self.hints.len() {
            self.widen(i, &param_types);
        }
        if param_count > 0 {
            self.widen(param_count - 1, &param_types);
        }
    }

    /// `widenHintsToCommonSupertypes`.
    fn widen(&mut self, param_count_of_widened: usize, widening: &[JClass]) {
        let Some(to_widen) = &mut self.hints[param_count_of_widened] else { return };
        let min = widening.len().min(to_widen.len());
        for i in 0..min {
            to_widen[i] = common_supertype_for_unwrapping_hint(&to_widen[i], &widening[i]);
        }
        if to_widen.len() > widening.len() {
            let component = widening[widening.len() - 1].clone();
            for t in to_widen.iter_mut().skip(widening.len()) {
                *t = common_supertype_for_unwrapping_hint(t, &component);
            }
        }
    }

    fn select(&self, all: &[JavaMethod], args: &[Option<Model>]) -> ModelResult<Selected> {
        if self.varargs { self.select_varargs(all, args) } else { self.select_fix(all, args) }
    }

    fn select_fix(&self, all: &[JavaMethod], args: &[Option<Model>]) -> ModelResult<Selected> {
        let n = args.len();
        let Some(Some(hints)) = self.hints.get(n) else {
            return Ok(Selected::Empty(Empty::wrong_number_of_arguments()));
        };
        let mut pojo = Vec::with_capacity(n);
        for (i, a) in args.iter().enumerate() {
            match try_unwrap_to(a.as_ref(), &hints[i])? {
                Some(v) => pojo.push(v),
                None => return Ok(Selected::Empty(Empty::cant_unwrap(i + 1))),
            }
        }
        match self.most_specific(all, &pojo) {
            Ok(idx) => {
                coerce_big_decimals(&all[idx].params, &mut pojo);
                Ok(Selected::Member(idx, pojo))
            }
            Err(e) => Ok(Selected::Empty(e(pojo))),
        }
    }

    fn select_varargs(&self, all: &[JavaMethod], args: &[Option<Model>]) -> ModelResult<Selected> {
        let n = args.len();
        let mut pojo: Vec<JavaValue> = vec![JavaValue::Null; n];
        let mut param_count = (n + 1).min(self.hints.len() - 1) as isize;
        'outer: while param_count >= 0 {
            let pc = param_count as usize;
            param_count -= 1;
            let Some(hints) = &self.hints[pc] else {
                if pc == 0 {
                    return Ok(Selected::Empty(Empty::wrong_number_of_arguments()));
                }
                continue;
            };
            for (i, a) in args.iter().enumerate() {
                let param_idx = if i < pc { i } else { pc - 1 };
                match try_unwrap_to(a.as_ref(), &hints[param_idx])? {
                    Some(v) => pojo[i] = v,
                    None => continue 'outer,
                }
            }
            break;
        }
        let idx = match self.most_specific(all, &pojo) {
            Ok(idx) => idx,
            Err(e) => return Ok(Selected::Empty(e(pojo))),
        };
        // replaceVarargsSectionWithArray
        let m = &all[idx];
        let param_count = m.params.len();
        let component = m.params[param_count - 1].component().unwrap().clone();
        let fix = param_count - 1;
        let mut with_array: Vec<JavaValue>;
        if pojo.len() != param_count {
            with_array = pojo[..fix].to_vec();
            let mut items = Vec::new();
            for (i, a) in args.iter().enumerate().skip(fix) {
                match try_unwrap_to(a.as_ref(), &component)? {
                    Some(v) => items.push(v),
                    None => return Ok(Selected::Empty(Empty::cant_unwrap(i + 1))),
                }
            }
            with_array.push(JavaValue::Array(component, items));
        } else {
            let Some(v) = try_unwrap_to(args[fix].as_ref(), &component)? else {
                return Ok(Selected::Empty(Empty::cant_unwrap(fix + 1)));
            };
            with_array = pojo;
            with_array[fix] = JavaValue::Array(component, vec![v]);
        }
        coerce_big_decimals(&m.params, &mut with_array);
        Ok(Selected::Member(idx, with_array))
    }

    /// `ArgumentTypes.getMostSpecific`, before 2.3.21.
    #[allow(clippy::type_complexity)]
    fn most_specific(
        &self,
        all: &[JavaMethod],
        args: &[JavaValue],
    ) -> Result<usize, Box<dyn FnOnce(Vec<JavaValue>) -> Empty>> {
        let types: Vec<JClass> = args.iter().map(JavaValue::class).collect();
        let applicables: Vec<usize> =
            self.members.iter().copied().filter(|&i| is_applicable(&all[i], &types, self.varargs)).collect();
        if applicables.is_empty() {
            return Err(Box::new(|u| Empty {
                description: "No compatible overloaded variation was found; declared parameter types and argument \
                              value types mismatch."
                    .into(),
                number_of_arguments_wrong: false,
                unwrapped: Some(u),
            }));
        }
        if applicables.len() == 1 {
            return Ok(applicables[0]);
        }
        let mut maximals: Vec<usize> = Vec::new();
        for a in applicables {
            let mut less_specific = false;
            let mut i = 0;
            while i < maximals.len() {
                let cmp = compare_parameter_list_preferability(&all[a].params, &all[maximals[i]].params, self.varargs);
                if cmp > 0 {
                    maximals.remove(i);
                    continue;
                } else if cmp < 0 {
                    less_specific = true;
                }
                i += 1;
            }
            if !less_specific {
                maximals.push(a);
            }
        }
        if maximals.len() > 1 {
            return Err(Box::new(|u| Empty {
                description: "Multiple compatible overloaded variations were found with the same priority.".into(),
                number_of_arguments_wrong: false,
                unwrapped: Some(u),
            }));
        }
        Ok(maximals[0])
    }
}

fn param_type(params: &[JClass], i: usize, varargs: bool) -> &JClass {
    if varargs && i >= params.len() - 1 { params[params.len() - 1].component().unwrap() } else { &params[i] }
}

/// `ArgumentTypes.compareParameterListPreferability`, the non-bugfixed branch.
fn compare_parameter_list_preferability(p1: &[JClass], p2: &[JClass], varargs: bool) -> i32 {
    let mut p1_more = false;
    let mut p2_more = false;
    for i in 0..p1.len() {
        let t1 = param_type(p1, i, varargs);
        let t2 = param_type(p2, i, varargs);
        if t1 != t2 {
            p1_more = p1_more || is_more_or_same_specific(t1, t2);
            p2_more = p2_more || is_more_or_same_specific(t2, t1);
        }
    }
    if p1_more {
        if p2_more { 0 } else { 1 }
    } else if p2_more {
        -1
    } else {
        0
    }
}

/// `ArgumentTypes.isApplicable` (`CONVERSION_DIFFICULTY_REFLECTION` or not; before 2.3.21 nothing needs FreeMarker's
/// own conversions).
fn is_applicable(m: &JavaMethod, types: &[JClass], varargs: bool) -> bool {
    let cl = types.len();
    let fl = m.params.len() - usize::from(varargs);
    if varargs {
        if cl < fl {
            return false;
        }
    } else if cl != fl {
        return false;
    }
    if !(0..fl).all(|i| is_method_invocation_convertible(&m.params[i], &types[i])) {
        return false;
    }
    if varargs {
        let component = m.params[fl].component().unwrap();
        return (fl..cl).all(|i| is_method_invocation_convertible(component, &types[i]));
    }
    true
}

/// `ArgumentTypes.isMethodInvocationConvertible`, before 2.3.21.
fn is_method_invocation_convertible(formal: &JClass, actual: &JClass) -> bool {
    use JClass::*;
    if formal.is_assignable_from(actual) {
        return true;
    }
    if !formal.is_primitive() {
        return false;
    }
    match formal {
        PrimBoolean => *actual == Boolean,
        PrimDouble if matches!(actual, Double | Float | Long | Integer | Short | Byte) => true,
        PrimInt if matches!(actual, Integer | Short | Byte) => true,
        PrimLong if matches!(actual, Long | Integer | Short | Byte) => true,
        PrimFloat if matches!(actual, Float | Long | Integer | Short | Byte) => true,
        PrimChar => *actual == Character,
        PrimByte if *actual == Byte => true,
        PrimShort if matches!(actual, Short | Byte) => true,
        _ => JClass::BigDecimal.is_assignable_from(actual) && formal.is_numerical(),
    }
}

/// `OverloadedMethods`: the members of one name, and the call with the pre-2.3.21 selection.
pub struct OverloadedMethods {
    members: Vec<JavaMethod>,
    fix: Subset,
    var: Option<Subset>,
}

impl OverloadedMethods {
    pub fn new(members: Vec<JavaMethod>) -> OverloadedMethods {
        let mut fix = Subset::new(false);
        let mut var: Option<Subset> = None;
        for (i, m) in members.iter().enumerate() {
            fix.add(i, m);
            if m.varargs {
                var.get_or_insert_with(|| Subset::new(true)).add(i, m);
            }
        }
        OverloadedMethods { members, fix, var }
    }

    /// `getMemberAndArguments` followed by the invocation.
    pub fn call(&self, owner: Option<&Owner>, args: &[Option<Model>]) -> ModelResult<JavaValue> {
        let fix_res = match self.fix.select(&self.members, args)? {
            Selected::Member(i, a) => return self.members[i].invoke(owner, &a),
            Selected::Empty(e) => e,
        };
        let var_res = match &self.var {
            Some(v) => match v.select(&self.members, args)? {
                Selected::Member(i, a) => return self.members[i].invoke(owner, &a),
                Selected::Empty(e) => Some(e),
            },
            None => None,
        };
        let mut msg = match &var_res {
            Some(v) if fix_res.number_of_arguments_wrong => error_message(v, Some(args)),
            Some(v) => format!(
                "When trying to call the non-varargs overloads:\n{}\nWhen trying to call the varargs overloads:\n{}",
                error_message(&fix_res, Some(args)),
                error_message(v, None)
            ),
            None => error_message(&fix_res, Some(args)),
        };
        msg.push_str("\nThe matching overload was searched among these members:\n");
        if self.members.is_empty() {
            msg.push_str("No members");
        } else {
            let decls: Vec<String> = self.members.iter().map(|m| format!("    {}", m.declaration())).collect();
            msg.push_str(&decls.join(",\n"));
        }
        if self.markup_tip_applies(args) {
            msg.push_str(&tips(&[PRE_2_3_21_TIP, MARKUP_OUTPUT_TO_STRING_TIP]));
        } else {
            msg.push_str(&tips(&[PRE_2_3_21_TIP]));
        }
        Err(ModelError::core(msg))
    }

    /// `addMarkupBITipAfterNoNoMarchIfApplicable`.
    fn markup_tip_applies(&self, args: &[Option<Model>]) -> bool {
        for (idx, a) in args.iter().enumerate() {
            if !a.as_ref().is_some_and(|m| m.as_markup().is_some()) {
                continue;
            }
            for m in &self.members {
                let n = m.params.len();
                let mut t = None;
                if m.varargs && idx + 1 >= n {
                    t = Some(m.params[n - 1].component().unwrap_or(&m.params[n - 1]));
                }
                if t.is_none() && idx < n {
                    t = Some(&m.params[idx]);
                }
                if t.is_some_and(|t| t.is_assignable_from(&JClass::String)) {
                    return true;
                }
            }
        }
        false
    }
}

/// `OverloadedMethods.toErrorMessage`.
fn error_message(res: &Empty, args: Option<&[Option<Model>]>) -> String {
    let mut s = res.description.clone();
    if let Some(args) = args {
        let types: Vec<String> = args.iter().map(|a| ftl_type_description(a.as_deref())).collect();
        s.push_str(&format!("\nThe FTL type of the argument values were: {}.", types.join(", ")));
    }
    if let Some(u) = &res.unwrapped {
        let types: Vec<String> =
            u.iter().map(|v| if v.is_null() { "Null".to_string() } else { v.class().short_name() }).collect();
        s.push_str(&format!("\nThe Java type of the argument values were: {}.", types.join(", ")));
    }
    s
}

// ---------------------------------------------------------------------------------------------------------------
// Models

/// `SimpleMethodModel`: a method of a bean that has no overloads; also a sequence (`m[i]` is `m(i)`).
pub struct SimpleMethodModel {
    method: JavaMethod,
    owner: Option<Owner>,
}

impl SimpleMethodModel {
    pub fn new(method: JavaMethod, owner: Option<Owner>) -> SimpleMethodModel {
        SimpleMethodModel { method, owner }
    }
}

impl TemplateModel for SimpleMethodModel {
    fn class_name(&self) -> &str {
        "freemarker.ext.beans.SimpleMethodModel"
    }
    fn primary_type_name(&self) -> Option<&str> {
        Some("method")
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
    fn explain_type_error(&self) -> Option<String> {
        let m = &self.method;
        m.returns.as_ref()?;
        let is_reader = |prefix: &str| {
            m.params.is_empty()
                && m.name.strip_prefix(prefix).and_then(|r| r.chars().next()).is_some_and(char::is_uppercase)
        };
        Some(if is_reader("get") {
            "Maybe using obj.something instead of obj.getSomething will yield the desired value.".into()
        } else if is_reader("is") {
            "Maybe using obj.something instead of obj.isSomething will yield the desired value.".into()
        } else {
            format!(
                "Maybe using obj.something({}) instead of obj.something will yield the desired value",
                if m.params.is_empty() { "" } else { "params" }
            )
        })
    }
}

impl MethodModel for SimpleMethodModel {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        let a = self.method.unwrap_arguments(&args)?;
        wrap(self.method.invoke(self.owner.as_ref(), &a)?)
    }
}

impl SequenceModel for SimpleMethodModel {
    fn size(&self) -> ModelResult<usize> {
        Err(ModelError::core(format!(
            "Getting the number of items or listing the items is not supported on this {} value, because this value \
             wraps the following Java method, not a real listable value: {}{}",
            ftl_type_description(Some(self)),
            self.method.to_java_string(),
            tips(&[
                "Maybe you should to call this method first and then do something with its return value.",
                "obj.someMethod(i) and obj.someMethod[i] does the same for this method, hence it's a \"+sequence\"."
            ])
        )))
    }
    fn get(&self, index: usize) -> ModelResult<Option<Model>> {
        self.exec(vec![Some(SimpleNumber::model(index as i32))])
    }
}

/// `OverloadedMethodsModel`: the methods of one name of a bean; also a sequence (`m[i]` is `m(i)`).
pub struct OverloadedMethodsModel {
    methods: OverloadedMethods,
    owner: Option<Owner>,
}

impl OverloadedMethodsModel {
    pub fn new(members: Vec<JavaMethod>, owner: Option<Owner>) -> OverloadedMethodsModel {
        OverloadedMethodsModel { methods: OverloadedMethods::new(members), owner }
    }
}

impl TemplateModel for OverloadedMethodsModel {
    fn class_name(&self) -> &str {
        "freemarker.ext.beans.OverloadedMethodsModel"
    }
    fn primary_type_name(&self) -> Option<&str> {
        Some("method")
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
    fn as_sequence(&self) -> Option<&dyn SequenceModel> {
        Some(self)
    }
}

impl MethodModel for OverloadedMethodsModel {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        wrap(self.methods.call(self.owner.as_ref(), &args)?)
    }
}

impl SequenceModel for OverloadedMethodsModel {
    fn size(&self) -> ModelResult<usize> {
        Err(ModelError::new("?size is unsupported for freemarker.ext.beans.OverloadedMethodsModel"))
    }
    fn get(&self, index: usize) -> ModelResult<Option<Model>> {
        self.exec(vec![Some(SimpleNumber::model(index as i32))])
    }
}

/// A Java object's class as the wrapper introspects it: its JavaBeans properties (by their getters) and its public
/// methods. Bodies close over the object's state.
pub struct Bean {
    /// The object's class name.
    pub class: String,
    /// Its `toString()`.
    pub to_string: String,
    properties: Vec<(String, String)>,
    methods: Vec<JavaMethod>,
}

impl Bean {
    pub fn new(class: impl Into<String>, to_string: impl Into<String>) -> Bean {
        Bean { class: class.into(), to_string: to_string.into(), properties: Vec::new(), methods: Vec::new() }
    }

    /// A public method returning `returns`.
    pub fn method(
        mut self,
        name: &str,
        params: &[JClass],
        varargs: bool,
        returns: JClass,
        body: impl Fn(&[JavaValue]) -> ModelResult<JavaValue> + 'static,
    ) -> Bean {
        self.methods.push(JavaMethod {
            name: name.to_string(),
            declaring_class: self.class.clone(),
            params: params.to_vec(),
            varargs,
            returns: Some(returns),
            is_static: false,
            is_constructor: false,
            body: Rc::new(body),
        });
        self
    }

    /// A public `void` method (its result is `null`; a `${obj.m}` type error tips no `()` for it).
    pub fn void_method(
        mut self,
        name: &str,
        params: &[JClass],
        varargs: bool,
        body: impl Fn(&[JavaValue]) -> ModelResult<()> + 'static,
    ) -> Bean {
        self.methods.push(JavaMethod {
            name: name.to_string(),
            declaring_class: self.class.clone(),
            params: params.to_vec(),
            varargs,
            returns: None,
            is_static: false,
            is_constructor: false,
            body: Rc::new(move |a: &[JavaValue]| body(a).map(|()| JavaValue::Null)),
        });
        self
    }

    /// A public no-argument method named like a reader (`getX`, or `isX` returning `boolean`): a method, and the
    /// JavaBeans property it reads (`_MethodUtil.getBeanPropertyNameFromReaderMethodName`).
    pub fn getter(self, name: &str, returns: JClass, body: impl Fn() -> ModelResult<JavaValue> + 'static) -> Bean {
        let property = bean_property_name_from_reader_method_name(name, &returns)
            .unwrap_or_else(|| panic!("{name} is not a reader method name"));
        let mut b = self.method(name, &[], false, returns, move |_| body());
        b.properties.push((property, name.to_string()));
        b
    }

    /// `BeansWrapper.setMethodSorter`: the introspected methods in this order instead of declaration order. The order
    /// in which a name's methods are added to its `OverloadedMethods` decides some pre-2.3.21 resolutions (the
    /// unwrapping hints are widened pairwise, and `getMostSpecific` is not order-independent).
    pub fn sort_methods(mut self, compare: impl FnMut(&JavaMethod, &JavaMethod) -> std::cmp::Ordering) -> Bean {
        self.methods.sort_by(compare);
        self
    }

    pub fn model(self) -> Model {
        Rc::new(BeanModel::new(Rc::new(self)))
    }
}

/// `_MethodUtil.getBeanPropertyNameFromReaderMethodName(name, returnType)`: the JavaBeans property a reader method
/// named `name` reads, `None` if it is not a reader.
pub fn bean_property_name_from_reader_method_name(name: &str, returns: &JClass) -> Option<String> {
    let rest = name
        .strip_prefix("get")
        .or_else(|| if *returns == JClass::PrimBoolean { name.strip_prefix("is") } else { None })
        .filter(|r| !r.is_empty())?;
    let mut chars = rest.chars();
    let c1 = chars.next()?;
    let c2 = chars.next();
    Some(if c1.is_uppercase() && c2.is_some_and(char::is_uppercase) {
        rest.to_string()
    } else {
        format!("{}{}", c1.to_lowercase(), &rest[c1.len_utf8()..])
    })
}

/// `StringModel` (`BeanModel`) over a [`Bean`]: its `toString()`, and its properties and methods as an extended hash.
pub struct BeanModel {
    bean: Rc<Bean>,
    method_models: RefCell<HashMap<String, Model>>,
}

impl BeanModel {
    pub fn new(bean: Rc<Bean>) -> BeanModel {
        BeanModel { bean, method_models: RefCell::new(HashMap::new()) }
    }

    fn key_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.bean.properties.iter().map(|(p, _)| p.clone()).collect();
        for m in &self.bean.methods {
            if !names.contains(&m.name) {
                names.push(m.name.clone());
            }
        }
        names
    }
}

impl TemplateModel for BeanModel {
    fn class_name(&self) -> &str {
        "freemarker.ext.beans.StringModel"
    }
    fn wrapped_class_name(&self) -> Option<&str> {
        Some(&self.bean.class)
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
    fn as_hash(&self) -> Option<&dyn HashModel> {
        Some(self)
    }
    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
    fn bean_is_empty(&self) -> Option<ModelResult<bool>> {
        Some(Ok(false))
    }
    fn bean_classic_string(&self) -> Option<String> {
        Some(self.bean.to_string.clone())
    }
    fn adapted_object(&self, _hint: &JClass) -> Option<JavaValue> {
        Some(JavaValue::Bean(self.bean.clone()))
    }
    fn wrapped_object(&self) -> Option<JavaValue> {
        Some(JavaValue::Bean(self.bean.clone()))
    }
}

impl BeanModel {
    /// `BeanModel.invokeGenericGet`: a key that is neither a property nor a method goes to the class's public
    /// `get(String)` method, or else its `get(Object)` (`ClassIntrospector`'s `GENERIC_GET_KEY`), if it has one.
    fn invoke_generic_get(&self, key: &str) -> ModelResult<Option<Model>> {
        let generic_get = [JClass::String, JClass::Object]
            .into_iter()
            .find_map(|t| self.bean.methods.iter().find(|m| m.name == "get" && !m.varargs && m.params == [t.clone()]));
        let Some(m) = generic_get else { return Ok(None) };
        // invokeMethod: whatever the method throws arrives as an InvocationTargetException.
        let v = (m.body)(&[JavaValue::String(key.to_string())]).map_err(|_| {
            ModelError::core(format!(
                "An error has occurred when reading existing sub-variable {}; see cause exception! The type of the \
                 containing value was: {}",
                jquote(key),
                ftl_type_description(Some(self))
            ))
        })?;
        wrap(v)
    }
}

impl ScalarModel for BeanModel {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        Ok(Some(self.bean.to_string.clone()))
    }
}

impl HashModel for BeanModel {
    fn get(&self, key: &str) -> ModelResult<Option<Model>> {
        if let Some((_, getter)) = self.bean.properties.iter().find(|(p, _)| p == key) {
            let m = self.bean.methods.iter().find(|m| &m.name == getter).unwrap();
            let v = (m.body)(&[]).map_err(|_| {
                ModelError::core(format!(
                    "An error has occurred when reading existing sub-variable {}; see cause exception! The type of \
                     the containing value was: {}",
                    jquote(key),
                    ftl_type_description(Some(self))
                ))
            })?;
            return wrap(v);
        }
        if let Some(m) = self.method_models.borrow().get(key) {
            return Ok(Some(m.clone()));
        }
        let members: Vec<JavaMethod> = self.bean.methods.iter().filter(|m| m.name == key).cloned().collect();
        let owner = Some(Owner { class: self.bean.class.clone(), to_string: self.bean.to_string.clone() });
        let model: Model = match members.len() {
            0 => return self.invoke_generic_get(key),
            1 => Rc::new(SimpleMethodModel::new(members.into_iter().next().unwrap(), owner)),
            _ => Rc::new(OverloadedMethodsModel::new(members, owner)),
        };
        self.method_models.borrow_mut().insert(key.to_string(), model.clone());
        Ok(Some(model))
    }
    fn is_empty(&self) -> ModelResult<bool> {
        Ok(false)
    }
    fn keys(&self) -> Option<ModelResult<Vec<Model>>> {
        Some(Ok(self.key_names().into_iter().map(SimpleScalar::model).collect()))
    }
    fn values(&self) -> Option<ModelResult<Vec<Option<Model>>>> {
        Some(self.key_names().iter().map(|k| self.get(k)).collect())
    }
    fn size(&self) -> Option<ModelResult<usize>> {
        Some(Ok(self.key_names().len()))
    }
}

/// A public constructor of a class `?new` can instantiate: its parameter types and body (returning the new object,
/// which must be a template model for `?new`).
pub fn constructor(
    class: &str,
    params: &[JClass],
    varargs: bool,
    body: impl Fn(&[JavaValue]) -> ModelResult<JavaValue> + 'static,
) -> JavaMethod {
    JavaMethod {
        name: class.to_string(),
        declaring_class: class.to_string(),
        params: params.to_vec(),
        varargs,
        returns: None,
        is_static: false,
        is_constructor: true,
        body: Rc::new(body),
    }
}

/// `BeansWrapper.newInstance(class, arguments)`: the constructor chosen as a method would be (overloaded ones with the
/// pre-2.3.21 rules), the new object wrapped.
pub fn new_instance(class: &str, constructors: &[JavaMethod], args: &[Option<Model>]) -> ModelResult<Option<Model>> {
    let v = match constructors {
        [] => return Err(ModelError::new(format!("Class {class} has no exposed constructors."))),
        [c] => {
            let a = c.unwrap_arguments(args)?;
            c.invoke(None, &a)?
        }
        many => OverloadedMethods::new(many.to_vec()).call(None, args)?,
    };
    wrap(v)
}
