// \0vite/modulepreload-polyfill.js
(function polyfill() {
	const relList = document.createElement("link").relList;
	if (relList && relList.supports && relList.supports("modulepreload")) return;
	for (const link of document.querySelectorAll("link[rel=\"modulepreload\"]")) processPreload(link);
	new MutationObserver((mutations) => {
		for (const mutation of mutations) {
			if (mutation.type !== "childList") continue;
			for (const node of mutation.addedNodes) if (node.tagName === "LINK" && node.rel === "modulepreload") processPreload(node);
		}
	}).observe(document, {
		childList: true,
		subtree: true
	});
	function getFetchOpts(link) {
		const fetchOpts = {};
		if (link.integrity) fetchOpts.integrity = link.integrity;
		if (link.referrerPolicy) fetchOpts.referrerPolicy = link.referrerPolicy;
		if (link.crossOrigin === "use-credentials") fetchOpts.credentials = "include";
		else if (link.crossOrigin === "anonymous") fetchOpts.credentials = "omit";
		else fetchOpts.credentials = "same-origin";
		return fetchOpts;
	}
	function processPreload(link) {
		if (link.ep) return;
		link.ep = true;
		const fetchOpts = getFetchOpts(link);
		fetch(link.href, fetchOpts);
	}
})();
// node_modules/zod/v4/core/util.js
function getEnumValues(entries) {
	const numericValues = Object.values(entries).filter((v) => typeof v === "number");
	return Object.entries(entries).filter(([k, _]) => numericValues.indexOf(+k) === -1).map(([_, v]) => v);
}
function joinValues(array, separator = "|") {
	return array.map((val) => stringifyPrimitive(val)).join(separator);
}
function jsonStringifyReplacer(_, value) {
	if (typeof value === "bigint") return value.toString();
	return value;
}
var Cached = class {
	constructor(getter) {
		this._getter = getter;
		this._value = void 0;
	}
	get value() {
		const getter = this._getter;
		if (getter !== void 0) {
			this._value = getter();
			this._getter = void 0;
		}
		return this._value;
	}
};
function cached(getter) {
	return new Cached(getter);
}
function nullish(input) {
	return input === null || input === void 0;
}
function cleanRegex(source) {
	const start = source.startsWith("^") ? 1 : 0;
	const end = source.endsWith("$") ? source.length - 1 : source.length;
	return source.slice(start, end);
}
function floatSafeRemainder(val, step) {
	const ratio = val / step;
	const roundedRatio = Math.round(ratio);
	const tolerance = 4 * Number.EPSILON * Math.max(Math.abs(ratio), 1);
	if (Math.abs(ratio - roundedRatio) < tolerance) return 0;
	return ratio - roundedRatio;
}
function assignProp(target, prop, value) {
	Object.defineProperty(target, prop, {
		value,
		writable: true,
		enumerable: true,
		configurable: true
	});
}
/**
* Whichever object a def's `shape` currently answers from: the one the caller passed until the first read, the frozen copy after it.
*
* Its keys and descriptors read without invoking anything, which is what lets a discriminated union check its discriminator, and the cycle walk read a shape, without resolving a getter that references the schema being constructed. A def that answers `shape` from an accessor of its own has none.
*/
function rawShape(def) {
	const desc = Object.getOwnPropertyDescriptor(def, "shape");
	return desc?.get ? desc.get.raw : desc?.value;
}
function sourceShape(schema) {
	return rawShape(schema._zod.def) ?? schema._zod.def.shape;
}
function deferProp(target, key, getter) {
	Object.defineProperty(target, key, {
		get() {
			const value = getter();
			assignProp(this, key, value);
			return value;
		},
		enumerable: true,
		configurable: true
	});
}
function putProp(target, key, value) {
	if (key in target) assignProp(target, key, value);
	else target[key] = value;
}
/**
* Copies `keys` of `source`'s shape onto `target`, each value passed through `wrap`.
*
* A key the source has resolved is copied through now, so the derived shape states it outright and nothing has to resolve it to learn what it holds. A key the source still defers stays deferred, and reads back through the source's own `shape`, so it resolves once and both shapes get that one schema.
*/
function mirrorShape(target, source, keys, wrap) {
	const raw = sourceShape(source);
	for (const key of keys) {
		const desc = Object.getOwnPropertyDescriptor(raw, key);
		if (!desc.enumerable) continue;
		if (desc.get) deferProp(target, key, () => {
			const value = source._zod.def.shape[key];
			return wrap ? wrap(value, key) : value;
		});
		else putProp(target, key, wrap ? wrap(desc.value, key) : desc.value);
	}
}
function mirrorProps(target, source) {
	for (const key of Reflect.ownKeys(source)) {
		const desc = Object.getOwnPropertyDescriptor(source, key);
		if (!desc.enumerable) continue;
		if (desc.get) deferProp(target, key, () => source[key]);
		else putProp(target, key, desc.value);
	}
}
function mergeDefs(...defs) {
	const mergedDescriptors = {};
	for (const def of defs) {
		const descriptors = Object.getOwnPropertyDescriptors(def);
		Object.assign(mergedDescriptors, descriptors);
	}
	return Object.defineProperties({}, mergedDescriptors);
}
function esc(str) {
	return JSON.stringify(str);
}
function slugify(input) {
	return input.toLowerCase().trim().replace(/[^\w\s-]/g, "").replace(/[\s_-]+/g, "-").replace(/^-+|-+$/g, "");
}
var captureStackTrace = "captureStackTrace" in Error ? Error.captureStackTrace : (..._args) => {};
function isObject(data) {
	return typeof data === "object" && data !== null && !Array.isArray(data);
}
var allowsEval = /* @__PURE__*/ cached(() => {
	if (globalConfig.jitless) return false;
	if (typeof navigator !== "undefined" && navigator?.userAgent?.includes("Cloudflare")) return false;
	try {
		new Function("");
		return true;
	} catch (_) {
		return false;
	}
});
function isPlainObject(o) {
	if (isObject(o) === false) return false;
	const ctor = o.constructor;
	if (ctor === void 0) return true;
	if (typeof ctor !== "function") return true;
	const prot = ctor.prototype;
	if (isObject(prot) === false) return false;
	if (Object.prototype.hasOwnProperty.call(prot, "isPrototypeOf") === false) return false;
	return true;
}
function shallowClone(o) {
	if (isPlainObject(o)) return { ...o };
	if (Array.isArray(o)) return [...o];
	if (o instanceof Map) return new Map(o);
	if (o instanceof Set) return new Set(o);
	return o;
}
var propertyKeyTypes = /* @__PURE__*/ new Set([
	"string",
	"number",
	"symbol"
]);
function escapeRegex(str) {
	return str.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}
function clone(inst, def, params) {
	const cl = new inst._zod.constr(def ?? inst._zod.def);
	if (!def || params?.parent) cl._zod.parent = inst;
	return cl;
}
function normalizeParams(_params) {
	const params = _params;
	if (!params) return {};
	if (typeof params === "string") return { error: () => params };
	if (params?.message !== void 0) {
		if (params?.error !== void 0) throw new Error("Cannot specify both `message` and `error` params");
		params.error = params.message;
	}
	delete params.message;
	if (typeof params.error === "string") return {
		...params,
		error: () => params.error
	};
	return params;
}
function stringifyPrimitive(value) {
	if (typeof value === "bigint") return value.toString() + "n";
	if (typeof value === "string") return `"${value}"`;
	return `${value}`;
}
function optionalKeys(shape) {
	return Object.keys(shape).filter((k) => {
		return shape[k]._zod.optin !== void 0 && shape[k]._zod.optout === "optional";
	});
}
var NUMBER_FORMAT_RANGES = /*@__PURE__*/ (() => ({
	safeint: [Number.MIN_SAFE_INTEGER, Number.MAX_SAFE_INTEGER],
	int32: [-2147483648, 2147483647],
	uint32: [0, 4294967295],
	float32: [-34028234663852886e22, 34028234663852886e22],
	float64: [-Number.MAX_VALUE, Number.MAX_VALUE]
}))();
var BIGINT_FORMAT_RANGES = {
	int64: [/* @__PURE__*/ BigInt("-9223372036854775808"), /* @__PURE__*/ BigInt("9223372036854775807")],
	uint64: [/* @__PURE__*/ BigInt(0), /* @__PURE__*/ BigInt("18446744073709551615")]
};
function pick(schema, mask) {
	const currDef = schema._zod.def;
	const checks = currDef.checks;
	if (checks && checks.length > 0) throw new Error(".pick() cannot be used on object schemas containing refinements");
	const newShape = {};
	mirrorShape(newShape, schema, maskedKeys(schema, mask));
	return clone(schema, mergeDefs(currDef, {
		shape: newShape,
		checks: []
	}));
}
function maskedKeys(schema, mask) {
	const raw = sourceShape(schema);
	const keys = [];
	for (const key of Reflect.ownKeys(mask)) {
		if (!Object.getOwnPropertyDescriptor(raw, key)?.enumerable) throw new Error(`Unrecognized key: "${String(key)}"`);
		if (mask[key]) keys.push(key);
	}
	return keys;
}
function omit(schema, mask) {
	const currDef = schema._zod.def;
	const checks = currDef.checks;
	if (checks && checks.length > 0) throw new Error(".omit() cannot be used on object schemas containing refinements");
	const omitted = new Set(maskedKeys(schema, mask));
	const newShape = {};
	mirrorShape(newShape, schema, Reflect.ownKeys(sourceShape(schema)).filter((key) => !omitted.has(key)));
	return clone(schema, mergeDefs(currDef, {
		shape: newShape,
		checks: []
	}));
}
function extend(schema, shape) {
	if (!isPlainObject(shape)) throw new Error("Invalid input to extend: expected a plain object");
	const checks = schema._zod.def.checks;
	if (checks && checks.length > 0) {
		const existingShape = sourceShape(schema);
		for (const key of Reflect.ownKeys(shape)) if (Object.getOwnPropertyDescriptor(existingShape, key) !== void 0) throw new Error("Cannot overwrite keys on object schemas containing refinements. Use `.safeExtend()` instead.");
	}
	return clone(schema, mergeDefs(schema._zod.def, { shape: extended(schema, shape) }));
}
function extended(schema, shape) {
	const newShape = {};
	mirrorShape(newShape, schema, Reflect.ownKeys(sourceShape(schema)));
	mirrorProps(newShape, shape);
	return newShape;
}
function safeExtend(schema, shape) {
	if (!isPlainObject(shape)) throw new Error("Invalid input to safeExtend: expected a plain object");
	return clone(schema, mergeDefs(schema._zod.def, { shape: extended(schema, shape) }));
}
function merge(a, b) {
	if (!b?._zod?.def) throw new Error("Invalid input to merge: expected an object schema. To merge a plain shape, use `.extend()`.");
	if (a._zod.def.checks?.length) throw new Error(".merge() cannot be used on object schemas containing refinements. Use .safeExtend() instead.");
	const newShape = {};
	mirrorShape(newShape, a, Reflect.ownKeys(sourceShape(a)));
	mirrorShape(newShape, b, Reflect.ownKeys(sourceShape(b)));
	return clone(a, mergeDefs(a._zod.def, {
		shape: newShape,
		get catchall() {
			return b._zod.def.catchall;
		},
		checks: b._zod.def.checks ?? []
	}));
}
function partial(Class, schema, mask, name = "partial") {
	const checks = schema._zod.def.checks;
	if (checks && checks.length > 0) throw new Error(`.${name}() cannot be used on object schemas containing refinements`);
	const selected = mask ? new Set(maskedKeys(schema, mask)) : void 0;
	const newShape = {};
	mirrorShape(newShape, schema, Reflect.ownKeys(sourceShape(schema)), Class && ((value, key) => selected && !selected.has(key) ? value : new Class({
		type: "optional",
		innerType: value
	})));
	return clone(schema, mergeDefs(schema._zod.def, {
		shape: newShape,
		checks: []
	}));
}
function required(Class, schema, mask) {
	const selected = mask ? new Set(maskedKeys(schema, mask)) : void 0;
	const newShape = {};
	mirrorShape(newShape, schema, Reflect.ownKeys(sourceShape(schema)), (value, key) => selected && !selected.has(key) ? value : new Class({
		type: "nonoptional",
		innerType: value
	}));
	return clone(schema, mergeDefs(schema._zod.def, { shape: newShape }));
}
function aborted(x, startIndex = 0) {
	if (x.aborted === true) return true;
	for (let i = startIndex; i < x.issues.length; i++) if (x.issues[i]?.continue !== true) return true;
	return false;
}
function explicitlyAborted(x, startIndex = 0) {
	if (x.aborted === true) return true;
	for (let i = startIndex; i < x.issues.length; i++) if (x.issues[i]?.continue === false) return true;
	return false;
}
function prefixIssues(path, issues) {
	return issues.map((iss) => {
		var _a;
		(_a = iss).path ?? (_a.path = []);
		iss.path.unshift(path);
		return iss;
	});
}
function unwrapMessage(message) {
	return typeof message === "string" ? message : message?.message;
}
/** The leading size checks of `defChecks` that set an upper bound, each paired with it. */
function sizeCaps(defChecks) {
	const caps = [];
	for (const ch of defChecks ?? []) {
		const d = ch._zod.def;
		if (!/_(length|size)$|_equals$/.test(d.check)) break;
		const max = d.maximum ?? d.length ?? d.size;
		if (max >= 0) caps.push([max, ch]);
	}
	return caps;
}
function attachSchema(issues, start, inst) {
	var _a;
	for (let i = start; i < issues.length; i++) (_a = issues[i]).schema ?? (_a.schema = inst);
}
function finalizeIssue(iss, ctx, config) {
	var _a;
	const traits = iss.inst?._zod?.traits;
	if (traits?.has("$ZodType")) {
		if (traits.has("$ZodCheck")) (_a = iss).schema ?? (_a.schema = iss.inst);
		else iss.schema = iss.inst;
	}
	const schemaError = iss.schema !== iss.inst ? iss.schema?._zod.def?.error : void 0;
	const message = iss.message ? iss.message : unwrapMessage(iss.inst?._zod.def?.error?.(iss)) ?? unwrapMessage(schemaError?.(iss)) ?? unwrapMessage(ctx?.error?.(iss)) ?? unwrapMessage(config.customError?.(iss)) ?? unwrapMessage(config.localeError?.(iss)) ?? "Invalid input";
	const full = {};
	for (const k of Object.keys(iss)) {
		if (k === "inst" || k === "schema" || k === "continue" || k === "input" || k === "__proto__") continue;
		full[k] = iss[k];
	}
	full.path ?? (full.path = []);
	full.message = message;
	if (ctx?.reportInput) full.input = iss.input;
	return full;
}
var highSurrogate = /[\uD800-\uDBFF]/;
function codePointLength(str) {
	const units = str.length;
	if (!highSurrogate.test(str)) return units;
	let count = units;
	for (let i = 0; i < units - 1; i++) if ((str.charCodeAt(i) & 64512) === 55296 && (str.charCodeAt(i + 1) & 64512) === 56320) {
		count--;
		i++;
	}
	return count;
}
function getLengthableOrigin(input) {
	if (Array.isArray(input)) return "array";
	if (typeof input === "string") return "string";
	return "unknown";
}
function parsedType(data) {
	const t = typeof data;
	switch (t) {
		case "number": return Number.isNaN(data) ? "nan" : "number";
		case "object": {
			if (data === null) return "null";
			if (Array.isArray(data)) return "array";
			const obj = data;
			if (obj && Object.getPrototypeOf(obj) !== Object.prototype && "constructor" in obj && obj.constructor) return obj.constructor.name;
		}
	}
	return t;
}
function issue(...args) {
	const [iss, input, inst] = args;
	if (typeof iss === "string") return {
		message: iss,
		code: "custom",
		input,
		inst
	};
	return { ...iss };
}
/**
* Installs a trait's members on its prototype. Each value builds that member for the instance on first read; the built value shadows the accessor as an own property, so a detached `const { parse } = schema` keeps working.
*
* Call this from a `proto` initializer, which runs once per prototype — never per instance.
*/
function members(proto, table) {
	for (const key in table) {
		const desc = Object.getOwnPropertyDescriptor(table, key);
		if (desc.get) Object.defineProperty(proto, key, {
			...desc,
			enumerable: false
		});
		else defineBound(proto, key, desc.value);
	}
}
/** Shadows a prototype member with an own value, so a getter that builds from the instance runs once. */
function own(inst, key, value, enumerable = true) {
	Object.defineProperty(inst, key, {
		configurable: true,
		writable: true,
		enumerable,
		value
	});
	return value;
}
/** Like {@link own}, for a member that was never an own data property and has to stay out of `Object.keys`. */
function hide(inst, key, value) {
	return own(inst, key, value, false);
}
/** Adds members a table derives from the instance: each builds on first read and shadows as own data, and assignment shadows the same way, as when these were own properties. */
/* @__NO_SIDE_EFFECTS__ */
function derived(computes, table) {
	for (const key in computes) {
		const compute = computes[key];
		Object.defineProperty(table, key, {
			configurable: true,
			enumerable: true,
			get() {
				return own(this, key, compute(this));
			},
			set(value) {
				own(this, key, value);
			}
		});
	}
	return table;
}
function defineBound(proto, key, fn) {
	Object.defineProperty(proto, key, {
		configurable: true,
		get() {
			return this == null ? fn : own(this, key, fn.bind(this));
		},
		set(value) {
			own(this, key, value);
		}
	});
}
/** Returns the prototype to install on, or `undefined` if this group is already installed on it. */
function claim(inst, sentinel) {
	const proto = Object.getPrototypeOf(inst);
	return sentinel in proto ? void 0 : proto;
}
var installing;
var broke = false;
var breaker = {
	configurable: true,
	get() {
		broke = true;
	}
};
/**
* Installs a lazily-derived internal on the `_zod` prototype of `inst`'s
* constructor, computed from the internals object itself and cached there on
* first read. One accessor per constructor rather than one per instance.
*/
function defineLazyInternal(inst, key, compute) {
	const proto = Object.getPrototypeOf(inst._zod);
	if (key in proto && installing !== inst._zod) {
		installing = void 0;
		return;
	}
	installing = inst._zod;
	Object.defineProperty(proto, key, {
		configurable: true,
		get() {
			Object.defineProperty(this, key, breaker);
			const outer = broke;
			broke = false;
			try {
				const value = compute(this);
				if (broke) delete this[key];
				else Object.defineProperty(this, key, {
					configurable: true,
					writable: true,
					value
				});
				broke = broke || outer;
				return value;
			} catch (err) {
				delete this[key];
				broke = broke || outer;
				throw err;
			}
		},
		set(value) {
			Object.defineProperty(this, key, {
				configurable: true,
				writable: true,
				value
			});
		}
	});
}
/**
* Installs `key` on `inst`'s prototype, computed by `make` on first read and cached there as an own
* data property. One accessor per constructor rather than one per instance, because an own accessor
* puts every instance after the first into v8 dictionary mode. The key doubles as the sentinel.
*/
function installLazyProp(inst, key, make, enumerable) {
	const proto = claim(inst, key);
	if (!proto) return;
	Object.defineProperty(proto, key, {
		configurable: true,
		get() {
			const desc = {
				configurable: true,
				writable: true,
				enumerable,
				value: void 0
			};
			Object.defineProperty(this, key, desc);
			desc.value = make(this);
			Object.defineProperty(this, key, desc);
			return desc.value;
		},
		set(value) {
			Object.defineProperty(this, key, {
				configurable: true,
				writable: true,
				enumerable,
				value
			});
		}
	});
}
/** Marks the thunk `_catch` synthesises for a constant catch value. `Function.length` cannot tell that thunk from a user callback — rest and defaulted parameters both report arity 0 — and a user callback reads `ctx.error`, whose issues only finalize correctly against the caller's per-parse error map. Provenance can say what arity cannot. A plain string key rather than `Symbol.for`, whose call at module scope no bundler can prove pure — the same shape that anchored `urlCanParse` into every build. */
var CONSTANT_CATCH = "~constantCatch";
/** Wraps a constant catch value in a thunk tagged with {@link CONSTANT_CATCH}. */
function constantCatch(value) {
	const fn = () => value;
	fn[CONSTANT_CATCH] = true;
	return fn;
}
// node_modules/zod/v4/core/core.js
var _a$1;
var _zodDesc = {
	value: void 0,
	enumerable: false
};
var _E = "captureStackTrace" in Error ? Error : null;
function newError(Definition) {
	const E = _E;
	if (E) {
		const saved = E.stackTraceLimit;
		if (typeof saved === "number") {
			try {
				E.stackTraceLimit = 0;
			} catch {
				_E = null;
				return new Definition();
			}
			try {
				return new Definition();
			} finally {
				E.stackTraceLimit = saved;
			}
		}
	}
	return new Definition();
}
/* @__NO_SIDE_EFFECTS__ */
function $constructor(name, initializer, proto, params) {
	const zodProto = {};
	function Internals(def) {
		this.def = def;
		this.constr = _;
		this.traits = /* @__PURE__ */ new Set();
	}
	Internals.prototype = zodProto;
	const protoMembers = proto;
	const initialized = protoMembers && /* @__PURE__ */ new WeakSet();
	function init(inst, def) {
		if (!inst._zod) {
			_zodDesc.value = new Internals(def);
			try {
				Object.defineProperty(inst, "_zod", _zodDesc);
			} finally {
				_zodDesc.value = void 0;
			}
		} else if (inst._zod.traits.has(name)) return;
		inst._zod.traits.add(name);
		initializer(inst, def);
		if (initialized) {
			const own = Object.getPrototypeOf(inst);
			const ctorProto = inst._zod.constr.prototype;
			let up = own;
			while (up && up !== ctorProto) up = Object.getPrototypeOf(up);
			const target = up ?? own;
			if (!initialized.has(target)) {
				initialized.add(target);
				members(target, protoMembers);
			}
		}
		const proto = _.prototype;
		for (const k in proto) {
			if (!Object.prototype.hasOwnProperty.call(proto, k)) continue;
			if (!(k in inst)) inst[k] = proto[k].bind(inst);
		}
	}
	const Parent = params?.Parent ?? Object;
	class Definition extends Parent {}
	Object.defineProperty(Definition, "name", { value: name });
	function _(def) {
		const inst = params?.Parent ? newError(Definition) : this;
		init(inst, def);
		const deferred = inst._zod.deferred;
		if (deferred) {
			for (const fn of deferred) fn();
			inst._zod.deferred = void 0;
		}
		const pp = globalThis.__zod_globalConfig?.postProcessor;
		if (pp) pp(inst);
		return inst;
	}
	Object.defineProperty(_, "init", { value: init });
	Object.defineProperty(_, Symbol.hasInstance, { value: (inst) => {
		if (params?.Parent && inst instanceof params.Parent) return true;
		return inst?._zod?.traits?.has(name);
	} });
	Object.defineProperty(_, "name", { value: name });
	return _;
}
var $ZodAsyncError = class extends Error {
	constructor() {
		super(`Encountered Promise during synchronous parse. Use .parseAsync() instead.`);
	}
};
var $ZodEncodeError = class extends Error {
	constructor(name) {
		super(`Encountered unidirectional transform during encode: ${name}`);
		this.name = "ZodEncodeError";
	}
};
(_a$1 = globalThis).__zod_globalConfig ?? (_a$1.__zod_globalConfig = {});
var globalConfig = globalThis.__zod_globalConfig;
function config(newConfig) {
	if (newConfig) Object.assign(globalConfig, newConfig);
	return globalConfig;
}
// node_modules/zod/v4/core/errors.js
function _getMessage() {
	const internals = this._zod;
	internals.message ?? (internals.message = JSON.stringify(internals.def, jsonStringifyReplacer, 2));
	return internals.message;
}
function _setMessage(value) {
	this._zod.message = value;
}
var _messageDesc = {
	get: _getMessage,
	set: _setMessage,
	enumerable: true,
	configurable: true
};
var _issuesDesc = {
	value: void 0,
	enumerable: false
};
var _installedToString = /* @__PURE__ */ new WeakSet([Object.prototype, Error.prototype]);
var initializer$1 = (inst, def) => {
	inst.name = "$ZodError";
	_issuesDesc.value = def;
	Object.defineProperty(inst, "issues", _issuesDesc);
	_issuesDesc.value = void 0;
	Object.defineProperty(inst, "message", _messageDesc);
	const proto = Object.getPrototypeOf(inst);
	if (!_installedToString.has(proto)) {
		_installedToString.add(proto);
		Object.defineProperty(proto, "toString", {
			configurable: true,
			enumerable: false,
			get() {
				const value = () => this.message;
				Object.defineProperty(this, "toString", {
					value,
					configurable: true,
					writable: true
				});
				return value;
			},
			set(value) {
				Object.defineProperty(this, "toString", {
					value,
					configurable: true,
					writable: true
				});
			}
		});
	}
};
var $ZodError = /* @__PURE__ */ $constructor("$ZodError", initializer$1);
/** Get-or-create `obj[key]` as an own data property. A path segment naming an inherited member
* ("toString", "constructor") would otherwise read through to the prototype, and assigning
* "__proto__" would hit the setter instead of creating a key. */
function node(obj, key, make) {
	if (!Object.prototype.hasOwnProperty.call(obj, key)) {
		if (key === "__proto__") Object.defineProperty(obj, key, {
			value: make(),
			writable: true,
			enumerable: true,
			configurable: true
		});
		else obj[key] = make();
	}
	return obj[key];
}
function flattenError(error, mapper = (issue) => issue.message) {
	const fieldErrors = {};
	const formErrors = [];
	for (const sub of error.issues) if (sub.path.length > 0) node(fieldErrors, sub.path[0], () => []).push(mapper(sub));
	else formErrors.push(mapper(sub));
	return {
		formErrors,
		fieldErrors
	};
}
function formatError(error, mapper = (issue) => issue.message) {
	const fieldErrors = { _errors: [] };
	const processError = (error, path = []) => {
		for (const issue of error.issues) if (issue.code === "invalid_union" && issue.errors.length) issue.errors.map((issues) => processError({ issues }, [...path, ...issue.path]));
		else if (issue.code === "invalid_key") processError({ issues: issue.issues }, [...path, ...issue.path]);
		else if (issue.code === "invalid_element") processError({ issues: issue.issues }, [...path, ...issue.path]);
		else {
			const fullpath = [...path, ...issue.path];
			if (fullpath.length === 0) fieldErrors._errors.push(mapper(issue));
			else {
				let curr = fieldErrors;
				let i = 0;
				while (i < fullpath.length) {
					const el = fullpath[i];
					const terminal = i === fullpath.length - 1;
					if (el === "_errors") {
						if (terminal) curr._errors.push(mapper(issue));
						i++;
						continue;
					}
					if (!Object.prototype.hasOwnProperty.call(curr, el)) Object.defineProperty(curr, el, {
						value: { _errors: [] },
						enumerable: true,
						writable: true,
						configurable: true
					});
					const node = curr[el];
					if (terminal) node._errors.push(mapper(issue));
					curr = node;
					i++;
				}
			}
		}
	};
	processError(error);
	return fieldErrors;
}
// node_modules/zod/v4/core/parse.js
function finalizeParams(callee, params) {
	return {
		callee: params?.callee ?? callee,
		Err: params?.Err
	};
}
var _parse = (_Err) => {
	const fn = (schema, value, _ctx, _params) => {
		const ctx = _ctx ? {
			..._ctx,
			async: false
		} : { async: false };
		const result = schema._zod.run({
			value,
			issues: []
		}, ctx);
		if (result instanceof Promise) throw new $ZodAsyncError();
		if (result.issues.length) {
			const e = new ((_params?.Err) ?? _Err)(result.issues.map((iss) => finalizeIssue(iss, ctx, config())));
			captureStackTrace(e, _params?.callee ?? fn);
			throw e;
		}
		return result.value;
	};
	return fn;
};
var _parseAsync = (_Err) => {
	const fn = async (schema, value, _ctx, params) => {
		const ctx = _ctx ? {
			..._ctx,
			async: true
		} : { async: true };
		let result = schema._zod.run({
			value,
			issues: []
		}, ctx);
		if (result instanceof Promise) result = await result;
		if (result.issues.length) {
			const e = new ((params?.Err) ?? _Err)(result.issues.map((iss) => finalizeIssue(iss, ctx, config())));
			captureStackTrace(e, params?.callee ?? fn);
			throw e;
		}
		return result.value;
	};
	return fn;
};
var _safeParse = (_Err) => (schema, value, _ctx) => {
	const ctx = _ctx ? {
		..._ctx,
		async: false
	} : { async: false };
	const result = schema._zod.run({
		value,
		issues: []
	}, ctx);
	if (result instanceof Promise) throw new $ZodAsyncError();
	return result.issues.length ? failure(_Err, result.issues, ctx) : {
		success: true,
		data: result.value
	};
};
function failure(Err, issues, ctx) {
	let error;
	return {
		success: false,
		get error() {
			if (!error) {
				error = new Err(issues.map((iss) => finalizeIssue(iss, ctx, config())));
				issues = void 0;
				ctx = void 0;
			}
			return error;
		},
		set error(e) {
			error = e;
			issues = void 0;
			ctx = void 0;
		}
	};
}
var _safeParseAsync = (_Err) => async (schema, value, _ctx) => {
	const ctx = _ctx ? {
		..._ctx,
		async: true
	} : { async: true };
	let result = schema._zod.run({
		value,
		issues: []
	}, ctx);
	if (result instanceof Promise) result = await result;
	return result.issues.length ? failure(_Err, result.issues, ctx) : {
		success: true,
		data: result.value
	};
};
var COMPILE_INVALID = /* @__PURE__ */ Symbol.for("zod.compile.invalid");
var COMPILE_FALLBACK = /* @__PURE__ */ Symbol.for("zod.compile.fallback");
var validate = ((schema, value, _ctx) => {
	const validator = schema._zod.bag.validator;
	if (validator !== void 0) {
		if (validator(value) !== COMPILE_INVALID) return true;
		if (validator.definite === true && _ctx === void 0) return false;
	}
	return validateFallback(schema, value, _ctx);
});
function validateFallback(schema, value, _ctx) {
	const ctx = _ctx ? {
		..._ctx,
		async: false,
		abortEarly: true
	} : {
		async: false,
		abortEarly: true
	};
	const fallbackRun = schema._zod.bag.fallbackRun;
	let result;
	if (fallbackRun) {
		ctx[COMPILE_FALLBACK] = true;
		result = fallbackRun({
			value,
			issues: []
		}, ctx);
	} else result = schema._zod.run({
		value,
		issues: []
	}, ctx);
	if (result instanceof Promise) throw new $ZodAsyncError();
	return result.issues.length === 0;
}
var validateAsync$1 = async (schema, value, _ctx) => {
	const ctx = _ctx ? {
		..._ctx,
		async: true,
		abortEarly: true
	} : {
		async: true,
		abortEarly: true
	};
	let result = schema._zod.run({
		value,
		issues: []
	}, ctx);
	if (result instanceof Promise) result = await result;
	return result.issues.length === 0;
};
var _encode = (_Err) => {
	const parse = _parse(_Err);
	const fn = (schema, value, _ctx, _params) => {
		const ctx = _ctx ? {
			..._ctx,
			direction: "backward"
		} : { direction: "backward" };
		return parse(schema, value, ctx, finalizeParams(fn, _params));
	};
	return fn;
};
var _decode = (_Err) => {
	const parse = _parse(_Err);
	const fn = (schema, value, _ctx, _params) => {
		return parse(schema, value, _ctx, finalizeParams(fn, _params));
	};
	return fn;
};
var _encodeAsync = (_Err) => {
	const parseAsync = _parseAsync(_Err);
	const fn = async (schema, value, _ctx, _params) => {
		const ctx = _ctx ? {
			..._ctx,
			direction: "backward"
		} : { direction: "backward" };
		return await parseAsync(schema, value, ctx, finalizeParams(fn, _params));
	};
	return fn;
};
var _decodeAsync = (_Err) => {
	const parseAsync = _parseAsync(_Err);
	const fn = async (schema, value, _ctx, _params) => {
		return await parseAsync(schema, value, _ctx, finalizeParams(fn, _params));
	};
	return fn;
};
var _safeEncode = (_Err) => (schema, value, _ctx) => {
	const ctx = _ctx ? {
		..._ctx,
		direction: "backward"
	} : { direction: "backward" };
	return _safeParse(_Err)(schema, value, ctx);
};
var _safeDecode = (_Err) => (schema, value, _ctx) => {
	return _safeParse(_Err)(schema, value, _ctx);
};
var _safeEncodeAsync = (_Err) => async (schema, value, _ctx) => {
	const ctx = _ctx ? {
		..._ctx,
		direction: "backward"
	} : { direction: "backward" };
	return _safeParseAsync(_Err)(schema, value, ctx);
};
var _safeDecodeAsync = (_Err) => async (schema, value, _ctx) => {
	return _safeParseAsync(_Err)(schema, value, _ctx);
};
// node_modules/zod/v4/core/regexes.js
/**
* @deprecated CUID v1 is deprecated by its authors due to information leakage
* (timestamps embedded in the id). Use {@link cuid2} instead.
* See https://github.com/paralleldrive/cuid.
*/
var cuid = /^[cC][0-9a-z]{6,}$/;
var cuid2 = /^[0-9a-z]+$/;
var ulid = /^[0-7][0-9A-HJKMNP-TV-Za-hjkmnp-tv-z]{25}$/;
var xid = /^[0-9a-vA-V]{20}$/;
var ksuid = /^[A-Za-z0-9]{27}$/;
var nanoid = /^[a-zA-Z0-9_-]{21}$/;
function nanoidOfLength(length) {
	return new RegExp(`^[a-zA-Z0-9_-]{${length}}$`);
}
/** ISO 8601-1 duration regex. Does not support the 8601-2 extensions like negative durations or fractional/negative components. */
var duration = /^P(?:(\d+W)|(?!.*W)(?=\d|T\d)(\d+Y)?(\d+M)?(\d+D)?(T(?=\d)(\d+H)?(\d+M)?(\d+([.,]\d+)?S)?)?)$/;
/** A regex for any UUID-like identifier: 8-4-4-4-12 hex pattern */
var guid = /^([0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12})$/;
/** Returns a regex for validating an RFC 9562/4122 UUID.
*
* @param version Optionally specify a version 1-8. If no version is specified, all versions are supported. */
var uuid = (version) => {
	if (!version) return /^([0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[1-8][0-9a-fA-F]{3}-[89abAB][0-9a-fA-F]{3}-[0-9a-fA-F]{12}|00000000-0000-0000-0000-000000000000|ffffffff-ffff-ffff-ffff-ffffffffffff)$/;
	return new RegExp(`^([0-9a-fA-F]{8}-[0-9a-fA-F]{4}-${version}[0-9a-fA-F]{3}-[89abAB][0-9a-fA-F]{3}-[0-9a-fA-F]{12})$`);
};
/** Practical email validation */
var email = /^(?:[A-Za-z0-9_'+\-]+\.)*[A-Za-z0-9_'+\-]*[A-Za-z0-9_+-]@(?:[A-Za-z0-9][A-Za-z0-9\-]*\.)+[A-Za-z]{2,}$/;
var _emoji$1 = `^(?=[\\s\\S]*[\\p{Extended_Pictographic}\\p{Regional_Indicator}\\u20E3])[\\p{Extended_Pictographic}\\p{Emoji_Component}]+$`;
function emoji() {
	return new RegExp(_emoji$1, "u");
}
var ipv4 = /^(?:(?:25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9][0-9]|[0-9])\.){3}(?:25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9][0-9]|[0-9])$/;
var ipv6 = /^(([0-9a-fA-F]{1,4}:){7}[0-9a-fA-F]{1,4}|([0-9a-fA-F]{1,4}:){1,7}:|([0-9a-fA-F]{1,4}:){1,6}:[0-9a-fA-F]{1,4}|([0-9a-fA-F]{1,4}:){1,5}(:[0-9a-fA-F]{1,4}){1,2}|([0-9a-fA-F]{1,4}:){1,4}(:[0-9a-fA-F]{1,4}){1,3}|([0-9a-fA-F]{1,4}:){1,3}(:[0-9a-fA-F]{1,4}){1,4}|([0-9a-fA-F]{1,4}:){1,2}(:[0-9a-fA-F]{1,4}){1,5}|[0-9a-fA-F]{1,4}:((:[0-9a-fA-F]{1,4}){1,6})|:((:[0-9a-fA-F]{1,4}){1,7}|:))$/;
var cidrv4 = /^((25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9][0-9]|[0-9])\.){3}(25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9][0-9]|[0-9])\/([0-9]|[1-2][0-9]|3[0-2])$/;
var cidrv6 = /^(([0-9a-fA-F]{1,4}:){7}[0-9a-fA-F]{1,4}|([0-9a-fA-F]{1,4}:){1,7}:|([0-9a-fA-F]{1,4}:){1,6}:[0-9a-fA-F]{1,4}|([0-9a-fA-F]{1,4}:){1,5}(:[0-9a-fA-F]{1,4}){1,2}|([0-9a-fA-F]{1,4}:){1,4}(:[0-9a-fA-F]{1,4}){1,3}|([0-9a-fA-F]{1,4}:){1,3}(:[0-9a-fA-F]{1,4}){1,4}|([0-9a-fA-F]{1,4}:){1,2}(:[0-9a-fA-F]{1,4}){1,5}|[0-9a-fA-F]{1,4}:((:[0-9a-fA-F]{1,4}){1,6})|:((:[0-9a-fA-F]{1,4}){1,7}|:))\/(12[0-8]|1[01][0-9]|[1-9]?[0-9])$/;
var base64 = /^$|^(?:[0-9a-zA-Z+/]{4})*(?:(?:[0-9a-zA-Z+/]{2}==)|(?:[0-9a-zA-Z+/]{3}=))?$/;
var base64url = /^(?:[A-Za-z0-9_-]{4})*(?:[A-Za-z0-9_-]{2,3})?$/;
var httpProtocol = /^https?$/;
var e164 = /^\+[1-9]\d{6,14}$/;
var dateSource = `(?:(?:\\d\\d[2468][048]|\\d\\d[13579][26]|\\d\\d0[48]|[02468][048]00|[13579][26]00)-02-29|\\d{4}-(?:(?:0[13578]|1[02])-(?:0[1-9]|[12]\\d|3[01])|(?:0[469]|11)-(?:0[1-9]|[12]\\d|30)|(?:02)-(?:0[1-9]|1\\d|2[0-8])))`;
/** Anchors a pattern source. The interpolation lives here rather than at the call site because
* esbuild will not drop a `@__PURE__` call whose own argument interpolates a variable, but it
* will drop `anchor(dateSource)`. Keeping it inline pinned `date` into every bundle. */
function anchor(source) {
	return new RegExp(`^${source}$`);
}
var date = /*@__PURE__*/ anchor(dateSource);
function timeSource(args) {
	const hhmm = `(?:[01]\\d|2[0-3]):[0-5]\\d`;
	return typeof args.precision === "number" ? args.precision === -1 ? `${hhmm}` : args.precision === 0 ? `${hhmm}:[0-5]\\d` : `${hhmm}:[0-5]\\d\\.\\d{${args.precision}}` : args.seconds ? `${hhmm}:[0-5]\\d(?:\\.\\d+)?` : `${hhmm}(?::[0-5]\\d(?:\\.\\d+)?)?`;
}
function time(args) {
	return new RegExp(`^${timeSource(args)}$`);
}
function datetime(args) {
	const opts = ["Z"];
	if (args.offset) opts.push(`([+-](?:[01]\\d|2[0-3]):[0-5]\\d)`);
	const qualified = `${timeSource({
		precision: args.precision,
		seconds: true
	})}(?:${opts.join("|")})`;
	const timeRegex = args.local ? `${qualified}|${timeSource({ precision: args.precision })}` : qualified;
	return new RegExp(`^${dateSource}T(?:${timeRegex})$`);
}
var anyString = /^[\s\S]{0,}$/;
var number$1 = /^-?\d+(?:\.\d+)?$/;
var boolean$1 = /^(?:true|false)$/i;
var lowercase = /^[^A-Z]*$/;
var uppercase = /^[^a-z]*$/;
// node_modules/zod/v4/core/checks.js
var $ZodCheck = /*@__PURE__*/ $constructor("$ZodCheck", (inst, def) => {
	var _a;
	inst._zod ?? (inst._zod = {});
	inst._zod.def = def;
	(_a = inst._zod).onattach ?? (_a.onattach = []);
});
/** Default `when` for length-based checks: run only on non-nullish values with a `length`. */
var _whenHasLength = (payload) => {
	const val = payload.value;
	return !nullish(val) && val.length !== void 0;
};
var numericOriginMap = {
	number: "number",
	bigint: "bigint",
	object: "date"
};
var $ZodCheckLessThan = /*@__PURE__*/ $constructor("$ZodCheckLessThan", (inst, def) => {
	$ZodCheck.init(inst, def);
	const origin = numericOriginMap[typeof def.value];
	inst._zod.check = (payload) => {
		if (def.inclusive ? payload.value <= def.value : payload.value < def.value) return;
		payload.issues.push({
			origin: numericOriginMap[typeof payload.value] ?? origin,
			code: "too_big",
			maximum: typeof def.value === "object" ? def.value.getTime() : def.value,
			input: payload.value,
			inclusive: def.inclusive,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodCheckGreaterThan = /*@__PURE__*/ $constructor("$ZodCheckGreaterThan", (inst, def) => {
	$ZodCheck.init(inst, def);
	const origin = numericOriginMap[typeof def.value];
	inst._zod.check = (payload) => {
		if (def.inclusive ? payload.value >= def.value : payload.value > def.value) return;
		payload.issues.push({
			origin: numericOriginMap[typeof payload.value] ?? origin,
			code: "too_small",
			minimum: typeof def.value === "object" ? def.value.getTime() : def.value,
			input: payload.value,
			inclusive: def.inclusive,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodCheckMultipleOf = /*@__PURE__*/ $constructor("$ZodCheckMultipleOf", (inst, def) => {
	$ZodCheck.init(inst, def);
	inst._zod.check = (payload) => {
		if (typeof payload.value !== typeof def.value) throw new Error("Cannot mix number and bigint in multiple_of check.");
		if (typeof payload.value === "bigint" ? def.value !== BigInt(0) && payload.value % def.value === BigInt(0) : floatSafeRemainder(payload.value, def.value) === 0) return;
		payload.issues.push({
			origin: typeof payload.value,
			code: "not_multiple_of",
			divisor: def.value,
			input: payload.value,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodCheckNumberFormat = /*@__PURE__*/ $constructor("$ZodCheckNumberFormat", (inst, def) => {
	$ZodCheck.init(inst, def);
	def.format = def.format || "float64";
	const isInt = def.format?.includes("int");
	const origin = isInt ? "int" : "number";
	const [minimum, maximum] = NUMBER_FORMAT_RANGES[def.format];
	inst._zod.check = (payload) => {
		const input = payload.value;
		if (isInt) {
			if (!Number.isInteger(input)) {
				payload.issues.push({
					expected: origin,
					format: def.format,
					code: "invalid_type",
					continue: false,
					input,
					inst
				});
				return;
			}
			if (!Number.isSafeInteger(input)) {
				if (input > 0) payload.issues.push({
					input,
					code: "too_big",
					maximum: Number.MAX_SAFE_INTEGER,
					note: "Integers must be within the safe integer range.",
					inst,
					origin,
					inclusive: true,
					continue: !def.abort
				});
				else payload.issues.push({
					input,
					code: "too_small",
					minimum: Number.MIN_SAFE_INTEGER,
					note: "Integers must be within the safe integer range.",
					inst,
					origin,
					inclusive: true,
					continue: !def.abort
				});
				return;
			}
		}
		if (input < minimum) payload.issues.push({
			origin: "number",
			input,
			code: "too_small",
			minimum,
			inclusive: true,
			inst,
			continue: !def.abort
		});
		if (input > maximum) payload.issues.push({
			origin: "number",
			input,
			code: "too_big",
			maximum,
			inclusive: true,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodCheckMaxLength = /*@__PURE__*/ $constructor("$ZodCheckMaxLength", (inst, def) => {
	var _a;
	$ZodCheck.init(inst, def);
	(_a = inst._zod.def).when ?? (_a.when = _whenHasLength);
	inst._zod.check = (payload) => {
		const input = payload.value;
		const units = input.length;
		if ((typeof input === "string" && units > def.maximum ? codePointLength(input) : units) <= def.maximum) return;
		const origin = getLengthableOrigin(input);
		payload.issues.push({
			origin,
			code: "too_big",
			maximum: def.maximum,
			inclusive: true,
			input,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodCheckMinLength = /*@__PURE__*/ $constructor("$ZodCheckMinLength", (inst, def) => {
	var _a;
	$ZodCheck.init(inst, def);
	(_a = inst._zod.def).when ?? (_a.when = _whenHasLength);
	inst._zod.check = (payload) => {
		const input = payload.value;
		const units = input.length;
		if ((typeof input === "string" && units >= def.minimum && units < def.minimum * 2 ? codePointLength(input) : units) >= def.minimum) return;
		const origin = getLengthableOrigin(input);
		payload.issues.push({
			origin,
			code: "too_small",
			minimum: def.minimum,
			inclusive: true,
			input,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodCheckLengthEquals = /*@__PURE__*/ $constructor("$ZodCheckLengthEquals", (inst, def) => {
	var _a;
	$ZodCheck.init(inst, def);
	(_a = inst._zod.def).when ?? (_a.when = _whenHasLength);
	inst._zod.check = (payload) => {
		const input = payload.value;
		const units = input.length;
		const length = typeof input === "string" && units >= def.length && units <= def.length * 2 ? codePointLength(input) : units;
		if (length === def.length) return;
		const origin = getLengthableOrigin(input);
		const tooBig = length > def.length;
		payload.issues.push({
			origin,
			...tooBig ? {
				code: "too_big",
				maximum: def.length
			} : {
				code: "too_small",
				minimum: def.length
			},
			inclusive: true,
			exact: true,
			input: payload.value,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodCheckStringFormat = /*@__PURE__*/ $constructor("$ZodCheckStringFormat", (inst, def) => {
	var _a, _b;
	$ZodCheck.init(inst, def);
	if (def.pattern) (_a = inst._zod).check ?? (_a.check = (payload) => {
		def.pattern.lastIndex = 0;
		if (def.pattern.test(payload.value)) return;
		payload.issues.push({
			origin: "string",
			code: "invalid_format",
			format: def.format,
			input: payload.value,
			...def.pattern ? { pattern: def.pattern.toString() } : {},
			inst,
			continue: !def.abort
		});
	});
	else (_b = inst._zod).check ?? (_b.check = () => {});
});
var $ZodCheckRegex = /*@__PURE__*/ $constructor("$ZodCheckRegex", (inst, def) => {
	$ZodCheckStringFormat.init(inst, def);
	inst._zod.check = (payload) => {
		def.pattern.lastIndex = 0;
		if (def.pattern.test(payload.value)) return;
		payload.issues.push({
			origin: "string",
			code: "invalid_format",
			format: "regex",
			input: payload.value,
			pattern: def.pattern.toString(),
			inst,
			continue: !def.abort
		});
	};
});
var $ZodCheckLowerCase = /*@__PURE__*/ $constructor("$ZodCheckLowerCase", (inst, def) => {
	def.pattern ?? (def.pattern = lowercase);
	$ZodCheckStringFormat.init(inst, def);
});
var $ZodCheckUpperCase = /*@__PURE__*/ $constructor("$ZodCheckUpperCase", (inst, def) => {
	def.pattern ?? (def.pattern = uppercase);
	$ZodCheckStringFormat.init(inst, def);
});
var $ZodCheckIncludes = /*@__PURE__*/ $constructor("$ZodCheckIncludes", (inst, def) => {
	$ZodCheck.init(inst, def);
	const escapedRegex = escapeRegex(def.includes);
	def.pattern = new RegExp(typeof def.position === "number" ? `^.{${def.position},}${escapedRegex}` : escapedRegex);
	inst._zod.check = (payload) => {
		if (payload.value.includes(def.includes, def.position)) return;
		payload.issues.push({
			origin: "string",
			code: "invalid_format",
			format: "includes",
			includes: def.includes,
			input: payload.value,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodCheckStartsWith = /*@__PURE__*/ $constructor("$ZodCheckStartsWith", (inst, def) => {
	$ZodCheck.init(inst, def);
	const pattern = new RegExp(`^${escapeRegex(def.prefix)}.*`);
	def.pattern ?? (def.pattern = pattern);
	inst._zod.check = (payload) => {
		if (payload.value.startsWith(def.prefix)) return;
		payload.issues.push({
			origin: "string",
			code: "invalid_format",
			format: "starts_with",
			prefix: def.prefix,
			input: payload.value,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodCheckEndsWith = /*@__PURE__*/ $constructor("$ZodCheckEndsWith", (inst, def) => {
	$ZodCheck.init(inst, def);
	const pattern = new RegExp(`.*${escapeRegex(def.suffix)}$`);
	def.pattern ?? (def.pattern = pattern);
	inst._zod.check = (payload) => {
		if (payload.value.endsWith(def.suffix)) return;
		payload.issues.push({
			origin: "string",
			code: "invalid_format",
			format: "ends_with",
			suffix: def.suffix,
			input: payload.value,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodCheckOverwrite = /*@__PURE__*/ $constructor("$ZodCheckOverwrite", (inst, def) => {
	$ZodCheck.init(inst, def);
	inst._zod.check = (payload) => {
		payload.value = def.tx(payload.value);
	};
});
// node_modules/zod/v4/core/doc.js
var Doc = class {
	constructor(args = [], closed = {}) {
		this.content = [];
		this.indent = 0;
		this.args = args;
		this.closed = closed;
	}
	indented(fn) {
		this.indent += 1;
		try {
			fn(this);
		} finally {
			this.indent -= 1;
		}
	}
	write(arg) {
		if (typeof arg === "function") {
			arg(this, { execution: "sync" });
			arg(this, { execution: "async" });
			return;
		}
		const lines = arg.split("\n").filter((x) => x);
		const minIndent = Math.min(...lines.map((x) => x.length - x.trimStart().length));
		const dedented = lines.map((x) => x.slice(minIndent)).map((x) => " ".repeat(this.indent * 2) + x);
		for (const line of dedented) this.content.push(line);
	}
	compile() {
		const F = Function;
		const content = this?.content ?? [``];
		return new F(...Object.keys(this.closed), `return function (${this.args.join(", ")}) {\n${content.join("\n")}\n};`)(...Object.values(this.closed));
	}
};
// node_modules/zod/v4/core/versions.js
var version$1 = {
	major: 4,
	minor: 6,
	patch: 7
};
// node_modules/zod/v4/core/schemas.js
var $ZodType = /*@__PURE__*/ $constructor("$ZodType", (inst, def) => {
	var _a;
	inst ?? (inst = {});
	inst._zod.def = def;
	inst._zod.bag = inst._zod.bag || {};
	inst._zod.version = version$1;
	const defChecks = inst._zod.def.checks;
	const checks = inst._zod.traits.has("$ZodCheck") ? [inst, ...defChecks ?? []] : defChecks?.length ? [...defChecks] : [];
	for (const ch of checks) for (const fn of ch._zod.onattach) fn(inst);
	if (checks.length === 0) {
		(_a = inst._zod).deferred ?? (_a.deferred = []);
		inst._zod.deferred?.push(() => {
			inst._zod.run = inst._zod.parse;
		});
	} else {
		const runChecks = (payload, checks, ctx) => {
			if (payload.memo) return payload;
			let isAborted = aborted(payload);
			let asyncResult;
			for (const ch of checks) {
				if (ch._zod.def.when) {
					if (explicitlyAborted(payload)) continue;
					if (!ch._zod.def.when(payload)) continue;
				} else if (isAborted) continue;
				const currLen = payload.issues.length;
				const _ = ch._zod.check(payload);
				if (_ instanceof Promise && ctx?.async === false) throw new $ZodAsyncError();
				if (asyncResult || _ instanceof Promise) asyncResult = (asyncResult ?? Promise.resolve()).then(async () => {
					await _;
					if (payload.issues.length === currLen) return;
					attachSchema(payload.issues, currLen, inst);
					if (!isAborted) isAborted = aborted(payload, currLen);
				});
				else {
					if (payload.issues.length === currLen) continue;
					attachSchema(payload.issues, currLen, inst);
					if (!isAborted) isAborted = aborted(payload, currLen);
				}
			}
			if (asyncResult) return asyncResult.then(() => {
				return payload;
			});
			return payload;
		};
		const handleCanaryResult = (canary, payload, ctx) => {
			if (aborted(canary)) {
				canary.aborted = true;
				return canary;
			}
			const checkResult = runChecks(payload, checks, ctx);
			if (checkResult instanceof Promise) {
				if (ctx.async === false) throw new $ZodAsyncError();
				return checkResult.then((checkResult) => inst._zod.parse(checkResult, ctx));
			}
			return inst._zod.parse(checkResult, ctx);
		};
		inst._zod.run = (payload, ctx) => {
			if (ctx.skipChecks) return inst._zod.parse(payload, ctx);
			if (ctx.direction === "backward") {
				const canary = inst._zod.parse({
					value: payload.value,
					issues: []
				}, {
					...ctx,
					skipChecks: true
				});
				if (canary instanceof Promise) return canary.then((canary) => {
					return handleCanaryResult(canary, payload, ctx);
				});
				return handleCanaryResult(canary, payload, ctx);
			}
			const result = inst._zod.parse(payload, ctx);
			if (result instanceof Promise) {
				if (ctx.async === false) throw new $ZodAsyncError();
				return result.then((result) => runChecks(result, checks, ctx));
			}
			return runChecks(result, checks, ctx);
		};
	}
}, {
	get "~standard"() {
		return hide(this, "~standard", standardProps(this));
	},
	set "~standard"(value) {
		own(this, "~standard", value);
	}
});
/** The Standard Schema surface for `inst`. Shared so wrappers can extend it without forcing it. */
var toStandardResult = (r, ctx) => r.issues.length ? { issues: r.issues.map((iss) => finalizeIssue(iss, ctx, config())) } : { value: r.value };
async function validateAsync(inst, value) {
	const ctx = { async: true };
	return toStandardResult(await inst._zod.run({
		value,
		issues: []
	}, ctx), ctx);
}
function standardProps(inst) {
	return {
		validate: (value) => {
			const ctx = { async: false };
			try {
				const r = inst._zod.run({
					value,
					issues: []
				}, ctx);
				if (!(r instanceof Promise)) return toStandardResult(r, ctx);
			} catch (_) {}
			return validateAsync(inst, value);
		},
		vendor: "zod",
		version: 1
	};
}
var $ZodString = /*@__PURE__*/ $constructor("$ZodString", (inst, def) => {
	$ZodType.init(inst, def);
	inst._zod.pattern = def.pattern ?? anyString;
	inst._zod.parse = (payload, _) => {
		if (def.coerce) try {
			payload.value = String(payload.value);
		} catch (_) {}
		if (typeof payload.value === "string") return payload;
		payload.issues.push({
			expected: "string",
			code: "invalid_type",
			input: payload.value,
			inst
		});
		return payload;
	};
});
var $ZodStringFormat = /*@__PURE__*/ $constructor("$ZodStringFormat", (inst, def) => {
	$ZodCheckStringFormat.init(inst, def);
	$ZodString.init(inst, def);
});
var $ZodGUID = /*@__PURE__*/ $constructor("$ZodGUID", (inst, def) => {
	def.pattern ?? (def.pattern = guid);
	$ZodStringFormat.init(inst, def);
});
var $ZodUUID = /*@__PURE__*/ $constructor("$ZodUUID", (inst, def) => {
	if (def.version) {
		const v = {
			v1: 1,
			v2: 2,
			v3: 3,
			v4: 4,
			v5: 5,
			v6: 6,
			v7: 7,
			v8: 8
		}[def.version];
		if (v === void 0) throw new Error(`Invalid UUID version: "${def.version}"`);
		def.pattern ?? (def.pattern = uuid(v));
	} else def.pattern ?? (def.pattern = uuid());
	$ZodStringFormat.init(inst, def);
});
var $ZodEmail = /*@__PURE__*/ $constructor("$ZodEmail", (inst, def) => {
	def.pattern ?? (def.pattern = email);
	$ZodStringFormat.init(inst, def);
});
function canParseURL(input) {
	try {
		if (typeof URL !== "undefined" && typeof URL.canParse === "function") return URL.canParse(input);
		new URL(input);
		return true;
	} catch {
		return false;
	}
}
function validateURL(trimmed, def) {
	if (!("normalize" in def) && !("hostname" in def) && !("protocol" in def)) return canParseURL(trimmed) || 2;
	return parseURLObject(trimmed, def);
}
/** Parses a URL while preserving the non-normalizing HTTP guard. */
function parseURLObject(trimmed, def) {
	if (!def.normalize && def.protocol?.source === httpProtocol.source && !/^https?:\/\//i.test(trimmed)) return 1;
	try {
		if (typeof URL !== "undefined") {
			const URLStatic = URL;
			if (typeof URLStatic.parse === "function") return URLStatic.parse(trimmed) ?? 2;
		}
		return new URL(trimmed);
	} catch {
		return 2;
	}
}
var asciiTabOrNewline = /[\t\n\r]/g;
/** The URL parser deletes every ASCII tab, LF and CR from its input before it parses, so `new URL("https://exa\nmple.com")` reports on `example.com`. Applying the same deletion to the returned value closes the half of that divergence which can move the host; the parser's other rewrite, stripping C0 controls at the edges, cannot. */
function stripTabAndNewline(value) {
	return value.replace(asciiTabOrNewline, "");
}
function urlHostnameOk(url, hostname) {
	hostname.lastIndex = 0;
	return hostname.test(url.hostname);
}
function urlProtocolOk(url, protocol) {
	protocol.lastIndex = 0;
	return protocol.test(url.protocol.endsWith(":") ? url.protocol.slice(0, -1) : url.protocol);
}
var $ZodURL = /*@__PURE__*/ $constructor("$ZodURL", (inst, def) => {
	$ZodStringFormat.init(inst, def);
	inst._zod.check = (payload) => {
		try {
			const trimmed = payload.value.trim();
			const url = validateURL(trimmed, def);
			if (url === 1) {
				payload.issues.push({
					code: "invalid_format",
					format: "url",
					note: "Invalid URL format",
					input: payload.value,
					inst,
					continue: !def.abort
				});
				return;
			}
			if (url === 2) {
				payload.issues.push({
					code: "invalid_format",
					format: "url",
					input: payload.value,
					inst,
					continue: !def.abort
				});
				return;
			}
			if (url === true) {
				payload.value = stripTabAndNewline(trimmed);
				return;
			}
			if (def.hostname && !urlHostnameOk(url, def.hostname)) payload.issues.push({
				code: "invalid_format",
				format: "url",
				note: "Invalid hostname",
				pattern: def.hostname.source,
				input: payload.value,
				inst,
				continue: !def.abort
			});
			if (def.protocol && !urlProtocolOk(url, def.protocol)) payload.issues.push({
				code: "invalid_format",
				format: "url",
				note: "Invalid protocol",
				pattern: def.protocol.source,
				input: payload.value,
				inst,
				continue: !def.abort
			});
			payload.value = def.normalize ? url.href : stripTabAndNewline(trimmed);
			return;
		} catch (_) {
			payload.issues.push({
				code: "invalid_format",
				format: "url",
				input: payload.value,
				inst,
				continue: !def.abort
			});
		}
	};
});
var $ZodEmoji = /*@__PURE__*/ $constructor("$ZodEmoji", (inst, def) => {
	def.pattern ?? (def.pattern = emoji());
	$ZodStringFormat.init(inst, def);
});
var $ZodNanoID = /*@__PURE__*/ $constructor("$ZodNanoID", (inst, def) => {
	if (def.length !== void 0 && (!Number.isInteger(def.length) || def.length < 1)) throw new Error(`Invalid nanoid length: ${def.length}`);
	def.pattern ?? (def.pattern = def.length === void 0 ? nanoid : nanoidOfLength(def.length));
	$ZodStringFormat.init(inst, def);
});
/**
* @deprecated CUID v1 is deprecated by its authors due to information leakage
* (timestamps embedded in the id). Use {@link $ZodCUID2} instead.
* See https://github.com/paralleldrive/cuid.
*/
var $ZodCUID = /*@__PURE__*/ $constructor("$ZodCUID", (inst, def) => {
	def.pattern ?? (def.pattern = cuid);
	$ZodStringFormat.init(inst, def);
});
var $ZodCUID2 = /*@__PURE__*/ $constructor("$ZodCUID2", (inst, def) => {
	def.pattern ?? (def.pattern = cuid2);
	$ZodStringFormat.init(inst, def);
});
var $ZodULID = /*@__PURE__*/ $constructor("$ZodULID", (inst, def) => {
	def.pattern ?? (def.pattern = ulid);
	$ZodStringFormat.init(inst, def);
});
var $ZodXID = /*@__PURE__*/ $constructor("$ZodXID", (inst, def) => {
	def.pattern ?? (def.pattern = xid);
	$ZodStringFormat.init(inst, def);
});
var $ZodKSUID = /*@__PURE__*/ $constructor("$ZodKSUID", (inst, def) => {
	def.pattern ?? (def.pattern = ksuid);
	$ZodStringFormat.init(inst, def);
});
var $ZodISODateTime = /*@__PURE__*/ $constructor("$ZodISODateTime", (inst, def) => {
	def.pattern ?? (def.pattern = datetime(def));
	$ZodStringFormat.init(inst, def);
});
var $ZodISODate = /*@__PURE__*/ $constructor("$ZodISODate", (inst, def) => {
	def.pattern ?? (def.pattern = date);
	$ZodStringFormat.init(inst, def);
});
var $ZodISOTime = /*@__PURE__*/ $constructor("$ZodISOTime", (inst, def) => {
	def.pattern ?? (def.pattern = time(def));
	$ZodStringFormat.init(inst, def);
});
var $ZodISODuration = /*@__PURE__*/ $constructor("$ZodISODuration", (inst, def) => {
	def.pattern ?? (def.pattern = duration);
	$ZodStringFormat.init(inst, def);
});
var $ZodIPv4 = /*@__PURE__*/ $constructor("$ZodIPv4", (inst, def) => {
	def.pattern ?? (def.pattern = ipv4);
	$ZodStringFormat.init(inst, def);
});
/** An IPv6 address is written with hex digits, colons and dots, and nothing else. The guard is what makes the check below an IPv6 check: `new URL("http://[...]")` parses an authority, not an address, so `@` and `\` re-delimit it and `"::@1\\"` validates against the host `0.0.0.1`. The URL parser also deletes ASCII tab, LF and CR rather than failing, which is how `"::1\n"` validated as `::1`. */
var ipv6Alphabet = /^[0-9a-fA-F:.]+$/;
function isValidIPv6(value) {
	if (!ipv6Alphabet.test(value)) return false;
	return canParseURL(`http://[${value}]`);
}
var $ZodIPv6 = /*@__PURE__*/ $constructor("$ZodIPv6", (inst, def) => {
	def.pattern ?? (def.pattern = ipv6);
	$ZodStringFormat.init(inst, def);
	inst._zod.check = (payload) => {
		if (!isValidIPv6(payload.value)) payload.issues.push({
			code: "invalid_format",
			format: "ipv6",
			input: payload.value,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodCIDRv4 = /*@__PURE__*/ $constructor("$ZodCIDRv4", (inst, def) => {
	def.pattern ?? (def.pattern = cidrv4);
	$ZodStringFormat.init(inst, def);
});
function isValidCIDRv6(value) {
	const parts = value.split("/");
	if (parts.length !== 2) return false;
	const [address, prefix] = parts;
	if (!prefix) return false;
	const prefixNum = Number(prefix);
	if (`${prefixNum}` !== prefix) return false;
	if (prefixNum < 0 || prefixNum > 128) return false;
	return isValidIPv6(address);
}
var $ZodCIDRv6 = /*@__PURE__*/ $constructor("$ZodCIDRv6", (inst, def) => {
	def.pattern ?? (def.pattern = cidrv6);
	$ZodStringFormat.init(inst, def);
	inst._zod.check = (payload) => {
		if (!isValidCIDRv6(payload.value)) payload.issues.push({
			code: "invalid_format",
			format: "cidrv6",
			input: payload.value,
			inst,
			continue: !def.abort
		});
	};
});
function isValidBase64(data) {
	if (data === "") return true;
	if (/\s/.test(data)) return false;
	if (data.length % 4 !== 0) return false;
	try {
		atob(data);
		return true;
	} catch {
		return false;
	}
}
var base64Charset = /^[0-9a-zA-Z+/]*={0,2}$/;
var $ZodBase64 = /*@__PURE__*/ $constructor("$ZodBase64", (inst, def) => {
	def.pattern ?? (def.pattern = base64Charset);
	$ZodStringFormat.init(inst, def);
	inst._zod.check = (payload) => {
		if (isValidBase64(payload.value)) return;
		payload.issues.push({
			code: "invalid_format",
			format: "base64",
			input: payload.value,
			inst,
			continue: !def.abort
		});
	};
});
var base64urlCharset = /^[A-Za-z0-9_-]*$/;
function isValidBase64URL(data) {
	if (!base64urlCharset.test(data)) return false;
	const base64 = data.replace(/[-_]/g, (c) => c === "-" ? "+" : "/");
	return isValidBase64(base64.padEnd(Math.ceil(base64.length / 4) * 4, "="));
}
var $ZodBase64URL = /*@__PURE__*/ $constructor("$ZodBase64URL", (inst, def) => {
	def.pattern ?? (def.pattern = base64urlCharset);
	$ZodStringFormat.init(inst, def);
	inst._zod.check = (payload) => {
		if (isValidBase64URL(payload.value)) return;
		payload.issues.push({
			code: "invalid_format",
			format: "base64url",
			input: payload.value,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodE164 = /*@__PURE__*/ $constructor("$ZodE164", (inst, def) => {
	def.pattern ?? (def.pattern = e164);
	$ZodStringFormat.init(inst, def);
});
function isValidJWT(token, algorithm = null) {
	try {
		const tokensParts = token.split(".");
		if (tokensParts.length !== 3) return false;
		const [header] = tokensParts;
		if (!header) return false;
		const parsedHeader = JSON.parse(atob(header));
		if ("typ" in parsedHeader && parsedHeader?.typ !== "JWT") return false;
		if (!parsedHeader.alg) return false;
		if (algorithm && (!("alg" in parsedHeader) || parsedHeader.alg !== algorithm)) return false;
		return true;
	} catch {
		return false;
	}
}
var $ZodJWT = /*@__PURE__*/ $constructor("$ZodJWT", (inst, def) => {
	$ZodStringFormat.init(inst, def);
	inst._zod.check = (payload) => {
		if (isValidJWT(payload.value, def.alg)) return;
		payload.issues.push({
			code: "invalid_format",
			format: "jwt",
			input: payload.value,
			inst,
			continue: !def.abort
		});
	};
});
var $ZodNumber = /*@__PURE__*/ $constructor("$ZodNumber", (inst, def) => {
	$ZodType.init(inst, def);
	inst._zod.pattern = number$1;
	inst._zod.parse = (payload, _ctx) => {
		if (def.coerce) try {
			payload.value = Number(payload.value);
		} catch (_) {}
		const input = payload.value;
		if (typeof input === "number" && !Number.isNaN(input) && Number.isFinite(input)) return payload;
		const received = typeof input === "number" ? Number.isNaN(input) ? "NaN" : !Number.isFinite(input) ? String(input) : void 0 : void 0;
		payload.issues.push({
			expected: "number",
			code: "invalid_type",
			input,
			inst,
			...received ? { received } : {}
		});
		return payload;
	};
});
var $ZodNumberFormat = /*@__PURE__*/ $constructor("$ZodNumberFormat", (inst, def) => {
	$ZodCheckNumberFormat.init(inst, def);
	$ZodNumber.init(inst, def);
});
var $ZodBoolean = /*@__PURE__*/ $constructor("$ZodBoolean", (inst, def) => {
	$ZodType.init(inst, def);
	inst._zod.pattern = boolean$1;
	inst._zod.parse = (payload, _ctx) => {
		if (def.coerce) try {
			payload.value = Boolean(payload.value);
		} catch (_) {}
		const input = payload.value;
		if (typeof input === "boolean") return payload;
		payload.issues.push({
			expected: "boolean",
			code: "invalid_type",
			input,
			inst
		});
		return payload;
	};
});
var $ZodUnknown = /*@__PURE__*/ $constructor("$ZodUnknown", (inst, def) => {
	$ZodType.init(inst, def);
	inst._zod.parse = (payload) => payload;
});
var $ZodNever = /*@__PURE__*/ $constructor("$ZodNever", (inst, def) => {
	$ZodType.init(inst, def);
	inst._zod.parse = (payload, _ctx) => {
		payload.issues.push({
			expected: "never",
			code: "invalid_type",
			input: payload.value,
			inst
		});
		return payload;
	};
});
function capSize(inst, size) {
	const caps = sizeCaps(inst._zod.def.checks);
	if (!caps.length) return;
	const cap = Math.min(...caps.map((c) => c[0]));
	const parse = inst._zod.parse;
	inst._zod.parse = (payload, ctx) => {
		const n = size(payload.value);
		if (n > cap && !ctx?.skipChecks && ctx?.direction !== "backward") {
			for (const [max, ch] of sizeCaps(inst._zod.def.checks)) if (n > max && ch._zod.def.when(payload)) {
				const start = payload.issues.length;
				ch._zod.check(payload);
				payload.issues[start].continue = false;
				attachSchema(payload.issues, start, inst);
				return payload;
			}
		}
		return parse(payload, ctx);
	};
}
var arraySize = (input) => Array.isArray(input) ? input.length : -1;
function handleArrayResult(result, final, index) {
	if (result.issues.length) final.issues.push(...prefixIssues(index, result.issues));
	final.value[index] = result.value;
}
var $ZodArray = /*@__PURE__*/ $constructor("$ZodArray", (inst, def) => {
	$ZodType.init(inst, def);
	const memo = globalConfig.memoizer;
	memo?.attach(inst);
	inst._zod.parse = (payload, ctx) => {
		const input = payload.value;
		if (!Array.isArray(input)) {
			payload.issues.push({
				expected: "array",
				code: "invalid_type",
				input,
				inst
			});
			return payload;
		}
		payload.value = memo ? memo.alloc(inst, payload, Array(input.length), ctx) : Array(input.length);
		const proms = [];
		const abortEarly = ctx?.abortEarly;
		for (let i = 0; i < input.length; i++) {
			const item = input[i];
			const result = def.element._zod.run({
				value: item,
				issues: []
			}, ctx);
			if (result instanceof Promise) proms.push(result.then((result) => handleArrayResult(result, payload, i)));
			else {
				handleArrayResult(result, payload, i);
				if (abortEarly && result.issues.length !== 0 && aborted(result)) break;
			}
		}
		if (proms.length) return Promise.all(proms).then(() => payload);
		return payload;
	};
	capSize(inst, arraySize);
});
function handlePropertyResult(result, final, key, input, optin, optout) {
	const isPresent = key in input;
	const isOptionalOut = optout === "optional";
	if (!isPresent && isOptionalOut && optin === "optional") return;
	if (result.issues.length) {
		if (optin !== void 0 && isOptionalOut && !isPresent) return;
		final.issues.push(...prefixIssues(key, result.issues));
	}
	if (!isPresent && optin === void 0) {
		if (!result.issues.length) final.issues.push({
			code: "invalid_type",
			expected: "nonoptional",
			input: void 0,
			path: [key]
		});
		return;
	}
	if (result.value === void 0) {
		if (isPresent || optin === "defaulted" && !isOptionalOut) final.value[key] = void 0;
	} else final.value[key] = result.value;
}
var NO_SYMBOL_KEYS = [];
function normalizeDef(def) {
	const keys = Object.keys(def.shape);
	const ownSymbols = Object.getOwnPropertySymbols(def.shape);
	const symbolKeys = ownSymbols.length ? ownSymbols : NO_SYMBOL_KEYS;
	const allKeys = symbolKeys.length ? [...keys, ...symbolKeys] : keys;
	for (const k of allKeys) if (!def.shape?.[k]?._zod?.traits?.has("$ZodType")) throw new Error(`Invalid element at key "${String(k)}": expected a Zod schema`);
	const okeys = optionalKeys(def.shape);
	return {
		...def,
		allKeys,
		symbolKeys,
		keySet: new Set(keys),
		numKeys: keys.length,
		optionalKeys: new Set(okeys)
	};
}
function handleCatchall(proms, input, payload, ctx, def, inst, abortEarly) {
	const unrecognized = [];
	const keySet = def.keySet;
	const _catchall = def.catchall._zod;
	const t = _catchall.def.type;
	const optin = _catchall.optin;
	const optout = _catchall.optout;
	let seen = 0;
	for (const key in input) {
		if (abortEarly && payload.issues.length !== seen) {
			if (aborted(payload, seen)) break;
			seen = payload.issues.length;
		}
		if (keySet.has(key)) continue;
		if (key === "__proto__") {
			if (t === "never") unrecognized.push(key);
			continue;
		}
		if (t === "never") {
			unrecognized.push(key);
			continue;
		}
		const r = _catchall.run({
			value: input[key],
			issues: []
		}, ctx);
		if (r instanceof Promise) proms.push(r.then((r) => handlePropertyResult(r, payload, key, input, optin, optout)));
		else handlePropertyResult(r, payload, key, input, optin, optout);
	}
	if (unrecognized.length) payload.issues.push({
		code: "unrecognized_keys",
		keys: unrecognized,
		input,
		inst,
		continue: true
	});
	if (!proms.length) return payload;
	return Promise.all(proms).then(() => {
		return payload;
	});
}
var $ZodObject = /*@__PURE__*/ $constructor("$ZodObject", (inst, def) => {
	$ZodType.init(inst, def);
	const desc = Object.getOwnPropertyDescriptor(def, "shape");
	const sh = desc?.get ? desc.get.raw : def.shape ?? {};
	if (sh) {
		const get = () => {
			const newSh = { ...sh };
			Object.defineProperty(def, "shape", { value: newSh });
			get.raw = newSh;
			return newSh;
		};
		get.raw = sh;
		Object.defineProperty(def, "shape", { get });
	}
	const _normalized = cached(() => normalizeDef(def));
	defineLazyInternal(inst, "propValues", (zod) => {
		const shape = zod.def.shape;
		const propValues = {};
		for (const key in shape) {
			const field = shape[key]._zod;
			if (field.values) {
				if (!Object.prototype.hasOwnProperty.call(propValues, key)) assignProp(propValues, key, /* @__PURE__ */ new Set());
				for (const v of field.values) propValues[key].add(v);
				if (field.optin !== void 0) propValues[key].add(void 0);
			}
		}
		return propValues;
	});
	const isObject$1 = isObject;
	const catchall = def.catchall;
	let value;
	const memo = globalConfig.memoizer;
	memo?.attach(inst);
	inst._zod.parse = (payload, ctx) => {
		value ?? (value = _normalized.value);
		const input = payload.value;
		if (!isObject$1(input)) {
			payload.issues.push({
				expected: "object",
				code: "invalid_type",
				input,
				inst
			});
			return payload;
		}
		payload.value = memo ? memo.alloc(inst, payload, {}, ctx) : {};
		const proms = [];
		const shape = value.shape;
		const abortEarly = ctx?.abortEarly;
		let seen = payload.issues.length;
		for (const key of value.allKeys) {
			if (abortEarly && payload.issues.length !== seen) {
				if (aborted(payload, seen)) break;
				seen = payload.issues.length;
			}
			if (key === "__proto__") continue;
			const el = shape[key];
			const optin = el._zod.optin;
			const optout = el._zod.optout;
			const r = el._zod.run({
				value: input[key],
				issues: []
			}, ctx);
			if (r instanceof Promise) proms.push(r.then((r) => handlePropertyResult(r, payload, key, input, optin, optout)));
			else handlePropertyResult(r, payload, key, input, optin, optout);
		}
		if (!catchall) return proms.length ? Promise.all(proms).then(() => payload) : payload;
		return handleCatchall(proms, input, payload, ctx, _normalized.value, inst, abortEarly === true);
	};
});
var $ZodObjectJIT = /*@__PURE__*/ $constructor("$ZodObjectJIT", (inst, def) => {
	$ZodObject.init(inst, def);
	const superParse = inst._zod.parse;
	const _normalized = cached(() => normalizeDef(def));
	const memo = globalConfig.memoizer;
	const generateFastpass = (shape) => {
		const normalized = _normalized.value;
		const syms = normalized.symbolKeys;
		const doc = new Doc(["payload", "ctx"], {
			shape,
			inst,
			memo,
			syms
		});
		const parseStr = (k) => `shape[${k}]._zod.run({ value: input[${k}], issues: [] }, ctx)`;
		const prefixStr = (id, k) => `
          let ${id}_ab = false;
          for (let i = 0; i < ${id}.issues.length; i++) {
            const iss = ${id}.issues[i];
            iss.path = iss.path ? [${k}, ...iss.path] : [${k}];
            payload.issues.push(iss);
            if (iss.continue !== true) ${id}_ab = true;
          }
          if (${id}_ab && ctx && ctx.abortEarly) {
            payload.value = newResult;
            return payload;
          }`;
		doc.write(`const input = payload.value;`);
		const ids = Object.create(null);
		let counter = 0;
		for (const key of normalized.allKeys) ids[key] = `key_${counter++}`;
		doc.write(memo ? `const newResult = memo.alloc(inst, payload, {}, ctx);` : `const newResult = {};`);
		for (const key of normalized.allKeys) {
			if (key === "__proto__") continue;
			const id = ids[key];
			const k = typeof key === "symbol" ? `syms[${syms.indexOf(key)}]` : esc(key);
			const isPresent = `${k} in input`;
			const schema = shape[key];
			const optin = schema?._zod?.optin;
			const isOptionalIn = optin !== void 0;
			const isOptionalOut = schema?._zod?.optout === "optional";
			doc.write(`const ${id} = ${parseStr(k)};`);
			if (isOptionalIn && isOptionalOut) {
				const assign = optin === "optional" ? `${id}_present` : `${id}.value !== undefined || ${id}_present`;
				doc.write(`
        const ${id}_present = ${isPresent};
        if (!${id}.issues.length || ${id}_present) {
          if (${id}.issues.length) {${prefixStr(id, k)}
          }

          if (${assign}) {
            newResult[${k}] = ${id}.value;
          }
        }

      `);
			} else if (!isOptionalIn) doc.write(`
        const ${id}_present = ${isPresent};
        if (${id}.issues.length) {${prefixStr(id, k)}
        }
        if (!${id}_present && !${id}.issues.length) {
          payload.issues.push({
            code: "invalid_type",
            expected: "nonoptional",
            input: undefined,
            path: [${k}]
          });
          if (ctx && ctx.abortEarly) {
            payload.value = newResult;
            return payload;
          }
        }

        if (${id}_present) {
          newResult[${k}] = ${id}.value;
        }

      `);
			else {
				doc.write(`
        if (${id}.issues.length) {${prefixStr(id, k)}
        }
      `);
				if (optin === "defaulted") doc.write(`newResult[${k}] = ${id}.value;`);
				else doc.write(`
        if (${id}.value !== undefined || ${isPresent}) {
          newResult[${k}] = ${id}.value;
        }
      `);
			}
		}
		doc.write(`payload.value = newResult;`);
		doc.write(`return payload;`);
		return doc.compile();
	};
	let fastpass;
	const isObject$2 = isObject;
	const jit = !globalConfig.jitless;
	const fastEnabled = jit && allowsEval.value;
	const catchall = def.catchall;
	let value;
	inst._zod.parse = (payload, ctx) => {
		value ?? (value = _normalized.value);
		const input = payload.value;
		if (!isObject$2(input)) {
			payload.issues.push({
				expected: "object",
				code: "invalid_type",
				input,
				inst
			});
			return payload;
		}
		if (jit && fastEnabled && ctx?.async === false && ctx.jitless !== true) {
			if (!fastpass) fastpass = generateFastpass(def.shape);
			payload = fastpass(payload, ctx);
			if (!catchall) return payload;
			return handleCatchall([], input, payload, ctx, value, inst, ctx?.abortEarly === true);
		}
		return superParse(payload, ctx);
	};
});
function handleUnionResults(results, final, inst, ctx) {
	for (const result of results) if (result.issues.length === 0) {
		final.value = result.value;
		return final;
	}
	const nonaborted = results.filter((r) => !aborted(r));
	if (nonaborted.length === 1) {
		final.value = nonaborted[0].value;
		return nonaborted[0];
	}
	final.issues.push({
		code: "invalid_union",
		input: final.value,
		inst,
		errors: results.map((result) => result.issues.map((iss) => finalizeIssue(iss, ctx, config())))
	});
	return final;
}
var $ZodUnion = /*@__PURE__*/ $constructor("$ZodUnion", (inst, def) => {
	$ZodType.init(inst, def);
	defineLazyInternal(inst, "optin", (zod) => zod.def.options.some((o) => o._zod.optin === "defaulted") ? "defaulted" : zod.def.options.some((o) => o._zod.optin !== void 0) ? "optional" : void 0);
	defineLazyInternal(inst, "optout", (zod) => zod.def.options.some((o) => o._zod.optout === "optional") ? "optional" : void 0);
	defineLazyInternal(inst, "values", (zod) => {
		if (zod.def.options.every((o) => o._zod.values)) return new Set(zod.def.options.flatMap((option) => Array.from(option._zod.values)));
	});
	defineLazyInternal(inst, "pattern", (zod) => {
		if (zod.def.options.every((o) => o._zod.pattern)) {
			const patterns = zod.def.options.map((o) => o._zod.pattern);
			return new RegExp(`^(${patterns.map((p) => cleanRegex(p.source)).join("|")})$`);
		}
	});
	const first = def.options.length === 1 ? def.options[0]._zod.run : null;
	inst._zod.parse = (payload, ctx) => {
		if (first) return first(payload, ctx);
		let async = false;
		const results = [];
		for (const option of def.options) {
			const result = option._zod.run({
				value: payload.value,
				issues: []
			}, ctx);
			if (result instanceof Promise) {
				results.push(result);
				async = true;
			} else {
				if (result.issues.length === 0) return result;
				results.push(result);
			}
		}
		if (!async) return handleUnionResults(results, payload, inst, ctx);
		return Promise.all(results).then((results) => {
			return handleUnionResults(results, payload, inst, ctx);
		});
	};
});
var $ZodIntersection = /*@__PURE__*/ $constructor("$ZodIntersection", (inst, def) => {
	$ZodType.init(inst, def);
	inst._zod.parse = (payload, ctx) => {
		const input = payload.value;
		const left = def.left._zod.run({
			value: input,
			issues: []
		}, ctx);
		const right = def.right._zod.run({
			value: input,
			issues: []
		}, ctx);
		if (left instanceof Promise || right instanceof Promise) return Promise.all([left, right]).then(([left, right]) => {
			return handleIntersectionResults(payload, left, right);
		});
		return handleIntersectionResults(payload, left, right);
	};
});
function mergeValues(a, b) {
	if (a === b) return {
		valid: true,
		data: a
	};
	if (a instanceof Date && b instanceof Date && +a === +b) return {
		valid: true,
		data: a
	};
	if (isPlainObject(a) && isPlainObject(b)) {
		const bKeys = Object.keys(b);
		const sharedKeys = Object.keys(a).filter((key) => bKeys.indexOf(key) !== -1);
		const newObj = {
			...a,
			...b
		};
		if (Object.prototype.hasOwnProperty.call(newObj, "__proto__")) delete newObj.__proto__;
		for (const key of sharedKeys) {
			if (key === "__proto__") continue;
			const sharedValue = mergeValues(a[key], b[key]);
			if (!sharedValue.valid) return {
				valid: false,
				mergeErrorPath: [key, ...sharedValue.mergeErrorPath]
			};
			newObj[key] = sharedValue.data;
		}
		return {
			valid: true,
			data: newObj
		};
	}
	if (Array.isArray(a) && Array.isArray(b)) {
		if (a.length !== b.length) return {
			valid: false,
			mergeErrorPath: []
		};
		const newArray = [];
		for (let index = 0; index < a.length; index++) {
			const itemA = a[index];
			const itemB = b[index];
			const sharedValue = mergeValues(itemA, itemB);
			if (!sharedValue.valid) return {
				valid: false,
				mergeErrorPath: [index, ...sharedValue.mergeErrorPath]
			};
			newArray.push(sharedValue.data);
		}
		return {
			valid: true,
			data: newArray
		};
	}
	return {
		valid: false,
		mergeErrorPath: []
	};
}
function handleIntersectionResults(result, left, right) {
	const unrecKeys = /* @__PURE__ */ new Map();
	let unrecIssue;
	const keyIssues = /* @__PURE__ */ new Map();
	const collect = (iss, side) => {
		let keys;
		if (iss.code === "unrecognized_keys" && !iss.path?.length) {
			unrecIssue ?? (unrecIssue = iss);
			keys = iss.keys;
		} else if (iss.code === "invalid_key" && iss.origin === "record" && iss.path?.length === 1) {
			const k = String(iss.path[0]);
			if (!keyIssues.has(k)) keyIssues.set(k, iss);
			keys = [k];
		} else return false;
		for (const k of keys) {
			if (!unrecKeys.has(k)) unrecKeys.set(k, {});
			unrecKeys.get(k)[side] = true;
		}
		return true;
	};
	for (const iss of left.issues) if (!collect(iss, "l")) result.issues.push(iss);
	for (const iss of right.issues) if (!collect(iss, "r")) result.issues.push(iss);
	const bothKeys = [...unrecKeys].filter(([, f]) => f.l && f.r).map(([k]) => k);
	if (bothKeys.length) {
		const aggregated = unrecIssue ? bothKeys.filter((k) => unrecIssue.keys.includes(k)) : [];
		if (aggregated.length) result.issues.push({
			...unrecIssue,
			keys: aggregated
		});
		for (const k of bothKeys) if (!aggregated.includes(k) && keyIssues.has(k)) result.issues.push(keyIssues.get(k));
	}
	const merged = mergeValues(left.value, right.value);
	if (!merged.valid) {
		if (aborted(result)) return result;
		throw new Error(`Unmergable intersection. Error path: ${JSON.stringify(merged.mergeErrorPath)}`);
	}
	result.value = merged.data;
	return result;
}
var $ZodTuple = /*@__PURE__*/ $constructor("$ZodTuple", (inst, def) => {
	$ZodType.init(inst, def);
	const items = def.items;
	const memo = globalConfig.memoizer;
	memo?.attach(inst);
	inst._zod.parse = (payload, ctx) => {
		const input = payload.value;
		if (!Array.isArray(input)) {
			payload.issues.push({
				input,
				inst,
				expected: "tuple",
				code: "invalid_type"
			});
			return payload;
		}
		payload.value = memo ? memo.alloc(inst, payload, [], ctx) : [];
		const proms = [];
		const optinStart = getTupleOptStart(items, "optin");
		const optoutStart = getTupleOptStart(items, "optout");
		if (!def.rest) {
			if (input.length < optinStart) {
				payload.issues.push({
					code: "too_small",
					minimum: optinStart,
					inclusive: true,
					input,
					inst,
					origin: "array"
				});
				return payload;
			}
			if (input.length > items.length) payload.issues.push({
				code: "too_big",
				maximum: items.length,
				inclusive: true,
				input,
				inst,
				origin: "array"
			});
		}
		const itemResults = new Array(items.length);
		const abortEarly = def.rest ? ctx?.abortEarly : void 0;
		let itemAborted = false;
		for (let i = 0; i < items.length; i++) {
			const r = items[i]._zod.run({
				value: input[i],
				issues: []
			}, ctx);
			if (r instanceof Promise) proms.push(r.then((rr) => {
				itemResults[i] = rr;
			}));
			else {
				itemResults[i] = r;
				if (abortEarly && !itemAborted && r.issues.length) itemAborted = aborted(r);
			}
		}
		if (def.rest && !itemAborted) {
			let i = items.length - 1;
			const rest = input.slice(items.length);
			let seen = payload.issues.length;
			for (const el of rest) {
				if (abortEarly && payload.issues.length !== seen) {
					if (aborted(payload, seen)) break;
					seen = payload.issues.length;
				}
				i++;
				const result = def.rest._zod.run({
					value: el,
					issues: []
				}, ctx);
				if (result instanceof Promise) proms.push(result.then((r) => handleTupleResult(r, payload, i)));
				else handleTupleResult(result, payload, i);
			}
		}
		if (proms.length) return Promise.all(proms).then(() => handleTupleResults(itemResults, payload, items, input, optoutStart));
		return handleTupleResults(itemResults, payload, items, input, optoutStart);
	};
});
function getTupleOptStart(items, key) {
	for (let i = items.length - 1; i >= 0; i--) if (!(key === "optin" ? items[i]._zod.optin !== void 0 : items[i]._zod.optout === "optional")) return i + 1;
	return 0;
}
function handleTupleResult(result, final, index) {
	if (result.issues.length) final.issues.push(...prefixIssues(index, result.issues));
	final.value[index] = result.value;
}
function handleTupleResults(itemResults, final, items, input, optoutStart) {
	for (let i = 0; i < items.length; i++) {
		const r = itemResults[i];
		const isPresent = i < input.length;
		if (!isPresent && i >= optoutStart && items[i]._zod.optin === "optional") {
			final.value.length = i;
			break;
		}
		if (r.issues.length) {
			if (!isPresent && i >= optoutStart) {
				final.value.length = i;
				break;
			}
			final.issues.push(...prefixIssues(i, r.issues));
		}
		final.value[i] = r.value;
	}
	for (let i = final.value.length - 1; i >= input.length; i--) if (items[i]._zod.optout === "optional" && final.value[i] === void 0) final.value.length = i;
	else break;
	return final;
}
var $ZodEnum = /*@__PURE__*/ $constructor("$ZodEnum", (inst, def) => {
	$ZodType.init(inst, def);
	const values = getEnumValues(def.entries);
	const valuesSet = new Set(values);
	inst._zod.values = valuesSet;
	defineLazyInternal(inst, "pattern", (zod) => {
		const patternValues = getEnumValues(zod.def.entries).filter((k) => propertyKeyTypes.has(typeof k));
		return new RegExp(patternValues.length ? `^(${patternValues.map((o) => escapeRegex(o.toString())).join("|")})$` : "^[^\\s\\S]$");
	});
	inst._zod.parse = (payload, _ctx) => {
		const input = payload.value;
		if (valuesSet.has(input)) return payload;
		payload.issues.push({
			code: "invalid_value",
			values,
			input,
			inst
		});
		return payload;
	};
});
var $ZodLiteral = /*@__PURE__*/ $constructor("$ZodLiteral", (inst, def) => {
	$ZodType.init(inst, def);
	const values = new Set(def.values);
	inst._zod.values = values;
	defineLazyInternal(inst, "pattern", (zod) => {
		const vals = zod.def.values;
		return new RegExp(vals.length ? `^(${vals.map((o) => typeof o === "string" ? escapeRegex(o) : o ? escapeRegex(o.toString()) : String(o)).join("|")})$` : "^[^\\s\\S]$");
	});
	inst._zod.parse = (payload, _ctx) => {
		const input = payload.value;
		if (values.has(input)) return payload;
		payload.issues.push({
			code: "invalid_value",
			values: def.values,
			input,
			inst
		});
		return payload;
	};
});
var $ZodTransform = /*@__PURE__*/ $constructor("$ZodTransform", (inst, def) => {
	$ZodType.init(inst, def);
	inst._zod.optin = "optional";
	globalConfig.memoizer?.guard(inst);
	inst._zod.parse = (payload, ctx) => {
		if (ctx.direction === "backward") throw new $ZodEncodeError(inst.constructor.name);
		const _out = def.transform(payload.value, payload);
		if (ctx.async) return (_out instanceof Promise ? _out : Promise.resolve(_out)).then((output) => {
			payload.value = output;
			return payload;
		});
		if (_out instanceof Promise) throw new $ZodAsyncError();
		payload.value = _out;
		return payload;
	};
});
function handleOptionalResult(payload, result) {
	payload.value = result.issues.length ? void 0 : result.value;
	return payload;
}
var $ZodOptional = /*@__PURE__*/ $constructor("$ZodOptional", (inst, def) => {
	$ZodType.init(inst, def);
	defineLazyInternal(inst, "optin", (zod) => zod.def.innerType._zod.optin === "defaulted" ? "defaulted" : "optional");
	inst._zod.optout = "optional";
	defineLazyInternal(inst, "values", (zod) => {
		const values = zod.def.innerType._zod.values;
		return values ? /* @__PURE__ */ new Set([...values, void 0]) : void 0;
	});
	defineLazyInternal(inst, "pattern", (zod) => {
		const pattern = zod.def.innerType._zod.pattern;
		return pattern ? new RegExp(`^(${cleanRegex(pattern.source)})?$`) : void 0;
	});
	inst._zod.parse = (payload, ctx) => {
		if (payload.value === void 0) {
			if (def.innerType._zod.optin !== "defaulted") return payload;
			const result = def.innerType._zod.run({
				value: payload.value,
				issues: []
			}, ctx);
			if (result instanceof Promise) return result.then((result) => handleOptionalResult(payload, result));
			return handleOptionalResult(payload, result);
		}
		return def.innerType._zod.run(payload, ctx);
	};
});
var $ZodExactOptional = /*@__PURE__*/ $constructor("$ZodExactOptional", (inst, def) => {
	$ZodOptional.init(inst, def);
	defineLazyInternal(inst, "values", (zod) => zod.def.innerType._zod.values);
	defineLazyInternal(inst, "pattern", (zod) => zod.def.innerType._zod.pattern);
	inst._zod.parse = (payload, ctx) => {
		return def.innerType._zod.run(payload, ctx);
	};
});
var $ZodNullable = /*@__PURE__*/ $constructor("$ZodNullable", (inst, def) => {
	$ZodType.init(inst, def);
	defineLazyInternal(inst, "optin", (zod) => zod.def.innerType._zod.optin);
	defineLazyInternal(inst, "optout", (zod) => zod.def.innerType._zod.optout);
	defineLazyInternal(inst, "pattern", (zod) => {
		const pattern = zod.def.innerType._zod.pattern;
		return pattern ? new RegExp(`^(${cleanRegex(pattern.source)}|null)$`) : void 0;
	});
	defineLazyInternal(inst, "values", (zod) => {
		return zod.def.innerType._zod.values ? /* @__PURE__ */ new Set([...zod.def.innerType._zod.values, null]) : void 0;
	});
	inst._zod.parse = (payload, ctx) => {
		if (payload.value === null) return payload;
		return def.innerType._zod.run(payload, ctx);
	};
});
var $ZodDefault = /*@__PURE__*/ $constructor("$ZodDefault", (inst, def) => {
	$ZodType.init(inst, def);
	inst._zod.optin = "defaulted";
	defineLazyInternal(inst, "values", (zod) => zod.def.innerType._zod.values);
	inst._zod.parse = (payload, ctx) => {
		if (ctx.direction === "backward") return def.innerType._zod.run(payload, ctx);
		if (payload.value === void 0) {
			payload.value = def.defaultValue;
			/**
			* $ZodDefault returns the default value immediately in forward direction.
			* It doesn't pass the default value into the validator ("prefault"). There's no reason to pass the default value through validation. The validity of the default is enforced by TypeScript statically. Otherwise, it's the responsibility of the user to ensure the default is valid. In the case of pipes with divergent in/out types, you can specify the default on the `in` schema of your ZodPipe to set a "prefault" for the pipe.   */
			return payload;
		}
		const result = def.innerType._zod.run(payload, ctx);
		if (result instanceof Promise) return result.then((result) => handleDefaultResult(result, def));
		return handleDefaultResult(result, def);
	};
});
function handleDefaultResult(payload, def) {
	if (payload.value === void 0) payload.value = def.defaultValue;
	return payload;
}
var $ZodPrefault = /*@__PURE__*/ $constructor("$ZodPrefault", (inst, def) => {
	$ZodType.init(inst, def);
	inst._zod.optin = "defaulted";
	defineLazyInternal(inst, "values", (zod) => zod.def.innerType._zod.values);
	inst._zod.parse = (payload, ctx) => {
		if (ctx.direction === "backward") return def.innerType._zod.run(payload, ctx);
		if (payload.value === void 0) payload.value = def.defaultValue;
		return def.innerType._zod.run(payload, ctx);
	};
});
var $ZodNonOptional = /*@__PURE__*/ $constructor("$ZodNonOptional", (inst, def) => {
	$ZodType.init(inst, def);
	defineLazyInternal(inst, "values", (zod) => {
		const v = zod.def.innerType._zod.values;
		return v ? new Set([...v].filter((x) => x !== void 0)) : void 0;
	});
	inst._zod.parse = (payload, ctx) => {
		const result = def.innerType._zod.run(payload, ctx);
		if (result instanceof Promise) return result.then((result) => handleNonOptionalResult(result, inst));
		return handleNonOptionalResult(result, inst);
	};
});
function handleNonOptionalResult(payload, inst) {
	if (!payload.issues.length && payload.value === void 0) payload.issues.push({
		code: "invalid_type",
		expected: "nonoptional",
		input: payload.value,
		inst
	});
	return payload;
}
function handleCatchResult(payload, result, def, ctx) {
	if (!result.issues.length) {
		payload.value = result.value;
		if (result.memo) payload.memo = true;
		return payload;
	}
	payload.value = def.catchValue({
		...result,
		value: payload.value,
		error: { issues: result.issues.map((iss) => finalizeIssue(iss, ctx, config())) },
		input: payload.value
	});
	return payload;
}
var $ZodCatch = /*@__PURE__*/ $constructor("$ZodCatch", (inst, def) => {
	$ZodType.init(inst, def);
	defineLazyInternal(inst, "optin", (zod) => zod.def.innerType._zod.optin === "defaulted" ? "defaulted" : "optional");
	defineLazyInternal(inst, "optout", (zod) => zod.def.innerType._zod.optout);
	defineLazyInternal(inst, "values", (zod) => zod.def.innerType._zod.values);
	inst._zod.parse = (payload, ctx) => {
		if (ctx.direction === "backward") return def.innerType._zod.run(payload, ctx);
		const result = def.innerType._zod.run({
			value: payload.value,
			issues: []
		}, ctx);
		if (result instanceof Promise) return result.then((result) => handleCatchResult(payload, result, def, ctx));
		return handleCatchResult(payload, result, def, ctx);
	};
});
var $ZodPipe = /*@__PURE__*/ $constructor("$ZodPipe", (inst, def) => {
	$ZodType.init(inst, def);
	defineLazyInternal(inst, "values", (zod) => zod.def.in._zod.values);
	defineLazyInternal(inst, "optin", (zod) => zod.def.in._zod.optin);
	defineLazyInternal(inst, "optout", (zod) => zod.def.out._zod.optout);
	defineLazyInternal(inst, "propValues", (zod) => zod.def.in._zod.propValues);
	inst._zod.parse = (payload, ctx) => {
		if (ctx.direction === "backward") {
			const right = def.out._zod.run(payload, ctx);
			if (right instanceof Promise) return right.then((right) => handlePipeResult(right, def.in, ctx));
			return handlePipeResult(right, def.in, ctx);
		}
		const left = def.in._zod.run(payload, ctx);
		if (left instanceof Promise) return left.then((left) => handlePipeResult(left, def.out, ctx));
		return handlePipeResult(left, def.out, ctx);
	};
});
function handlePipeResult(left, next, ctx) {
	if (left.issues.some((iss) => iss.code !== "unrecognized_keys")) {
		left.aborted = true;
		return left;
	}
	return next._zod.run({
		value: left.value,
		issues: left.issues
	}, ctx);
}
var $ZodReadonly = /*@__PURE__*/ $constructor("$ZodReadonly", (inst, def) => {
	$ZodType.init(inst, def);
	defineLazyInternal(inst, "propValues", (zod) => zod.def.innerType._zod.propValues);
	defineLazyInternal(inst, "values", (zod) => zod.def.innerType._zod.values);
	defineLazyInternal(inst, "optin", (zod) => zod.def.innerType?._zod?.optin);
	defineLazyInternal(inst, "optout", (zod) => zod.def.innerType?._zod?.optout);
	inst._zod.parse = (payload, ctx) => {
		if (ctx.direction === "backward") return def.innerType._zod.run(payload, ctx);
		const result = def.innerType._zod.run(payload, ctx);
		if (result instanceof Promise) return result.then(handleReadonlyResult);
		return handleReadonlyResult(result);
	};
});
function handleReadonlyResult(payload) {
	if (!payload.memo) payload.value = Object.freeze(payload.value);
	return payload;
}
var $ZodCustom = /*@__PURE__*/ $constructor("$ZodCustom", (inst, def) => {
	$ZodCheck.init(inst, def);
	$ZodType.init(inst, def);
	inst._zod.parse = (payload, _) => {
		return payload;
	};
	inst._zod.check = (payload) => {
		const input = payload.value;
		const r = def.fn(input);
		if (r instanceof Promise) return r.then((r) => handleRefineResult(r, payload, input, inst));
		handleRefineResult(r, payload, input, inst);
	};
});
function handleRefineResult(result, payload, input, inst) {
	if (!result) {
		const _iss = {
			code: "custom",
			input,
			inst,
			path: [...inst._zod.def.path ?? []],
			continue: !inst._zod.def.abort
		};
		if (inst._zod.def.params) _iss.params = inst._zod.def.params;
		payload.issues.push(issue(_iss));
	}
}
// node_modules/zod/v4/core/memoizer.js
var $ZodCyclicError = class extends Error {
	constructor() {
		super(`Cannot parse a reference cycle that closes through a transform`);
		this.name = "ZodCyclicError";
	}
};
/** Keyed off the context object every schema in one parse call already shares. */
var STATE = "~memo";
var NO_ISSUES = [];
function isRef(value) {
	return value !== null && typeof value === "object";
}
function cloneIssues(issues) {
	return issues.map((iss) => iss.path ? {
		...iss,
		path: iss.path.slice()
	} : { ...iss });
}
var recursive = /*@__PURE__*/ new WeakMap();
/** What the walk established, in order of certainty: ordered so the strongest answer among children wins. */
var NONE = 0;
var ASSUMED = 1;
var PROVEN = 2;
/** Whether this schema's subtree contains a cycle, so one parse can re-enter it. */
function isRecursive(inst, stack, resolve) {
	const cached = recursive.get(inst);
	if (cached !== void 0) return cached ? PROVEN : NONE;
	if (stack.has(inst)) return PROVEN;
	stack.add(inst);
	let result = NONE;
	const check = (child) => {
		if (result !== PROVEN && child?._zod) {
			const answer = isRecursive(child, stack, resolve);
			if (answer > result) result = answer;
		}
	};
	const shape = (sh, spread) => {
		let answer = NONE;
		for (const key of Reflect.ownKeys(sh)) {
			const desc = Object.getOwnPropertyDescriptor(sh, key);
			if (spread && !desc.enumerable) continue;
			const child = desc.get ? ASSUMED : desc.value?._zod ? isRecursive(desc.value, stack, resolve) : NONE;
			if (child > answer) answer = child;
		}
		return answer;
	};
	const merge = (answer) => {
		if (answer > result) result = answer;
	};
	const def = inst._zod.def;
	switch (def.type) {
		case "object": {
			const raw = rawShape(def);
			merge(raw ? shape(raw, true) : ASSUMED);
			check(def.catchall);
			break;
		}
		case "array":
			check(def.element);
			break;
		case "tuple":
			for (const el of def.items) check(el);
			check(def.rest);
			break;
		case "record":
		case "map":
			check(def.keyType);
			check(def.valueType);
			break;
		case "set":
			check(def.valueType);
			break;
		case "union":
			for (const el of def.options) check(el);
			break;
		case "intersection":
			check(def.left);
			check(def.right);
			break;
		case "optional":
		case "nullable":
		case "default":
		case "prefault":
		case "catch":
		case "readonly":
		case "nonoptional":
		case "promise":
		case "success":
			check(def.innerType);
			break;
		case "pipe":
			check(def.in);
			check(def.out);
			break;
		case "function":
			check(def.input);
			check(def.output);
			break;
		case "lazy": {
			const inner = def._cachedInner ?? (resolve ? inst._zod.innerType : void 0);
			merge(inner ? isRecursive(inner, stack, false) : ASSUMED);
			break;
		}
		case "template_literal":
		case "string":
		case "number":
		case "int":
		case "boolean":
		case "bigint":
		case "symbol":
		case "undefined":
		case "null":
		case "void":
		case "never":
		case "any":
		case "unknown":
		case "date":
		case "nan":
		case "enum":
		case "literal":
		case "file":
		case "transform":
		case "custom": break;
		default: for (const key in def) {
			const desc = Object.getOwnPropertyDescriptor(def, key);
			if (!desc || desc.get) continue;
			const value = desc.value;
			if (!value || typeof value !== "object") continue;
			if (value._zod) check(value);
			else if (Array.isArray(value)) for (const el of value) check(el);
		}
	}
	stack.delete(inst);
	return settle(inst, result);
}
/** An assumed answer must not outlive the resolution that settles it, so only a certain one is cached. */
function settle(inst, answer) {
	if (answer !== ASSUMED) recursive.set(inst, answer === PROVEN);
	return answer;
}
function bucketFor(state, inst) {
	let bucket = state.buckets.get(inst);
	if (!bucket) {
		bucket = /* @__PURE__ */ new WeakMap();
		state.buckets.set(inst, bucket);
	}
	return bucket;
}
var handoff;
var open = [];
var memo = {
	alloc(_inst, payload, empty) {
		const bucket = handoff;
		if (!bucket) return empty;
		handoff = void 0;
		const entry = {
			value: empty,
			issues: null
		};
		bucket.set(payload.value, entry);
		open.push(entry);
		return empty;
	},
	guard(inst) {
		var _a;
		(_a = inst._zod).deferred ?? (_a.deferred = []);
		inst._zod.deferred.push(() => {
			const base = inst._zod.parse;
			const wrapped = (payload, ctx) => {
				if (ctx.direction !== "backward" && isBackEdge(ctx, payload.value)) throw new $ZodCyclicError();
				return base(payload, ctx);
			};
			inst._zod.parse = wrapped;
			if (inst._zod.run === base) inst._zod.run = wrapped;
		});
	},
	attach(inst) {
		var _a;
		let isRecursiveInst;
		let rechecked = false;
		let lastCtx;
		let lastBucket;
		(_a = inst._zod).deferred ?? (_a.deferred = []);
		inst._zod.deferred.push(() => {
			const base = inst._zod.parse;
			const wrapped = (payload, ctx) => {
				if (isRecursiveInst === void 0) {
					const walked = isRecursive(inst, /* @__PURE__ */ new Set(), false);
					if (walked === NONE) {
						inst._zod.parse = base;
						if (inst._zod.run === wrapped) inst._zod.run = base;
						return base(payload, ctx);
					}
					if (walked === PROVEN || rechecked) isRecursiveInst = true;
					else rechecked = true;
				}
				const input = payload.value;
				if (!isRef(input)) return base(payload, ctx);
				let state = ctx[STATE];
				if (!state) {
					state = {
						buckets: /* @__PURE__ */ new WeakMap(),
						backEdges: void 0
					};
					ctx[STATE] = state;
				}
				let bucket;
				if (lastCtx === ctx) bucket = lastBucket;
				else {
					bucket = bucketFor(state, inst);
					lastCtx = ctx;
					lastBucket = bucket;
				}
				const hit = bucket.get(input);
				if (hit) {
					payload.value = hit.value;
					if (hit.issues) {
						if (hit.issues.length) payload.issues.push(...cloneIssues(hit.issues));
					} else {
						payload.memo = true;
						state.backEdges ?? (state.backEdges = /* @__PURE__ */ new WeakSet());
						state.backEdges.add(hit.value);
					}
					return payload;
				}
				handoff = bucket;
				const depth = open.length;
				const result = base(payload, ctx);
				handoff = void 0;
				const entry = open.length > depth ? open.pop() : void 0;
				if (result instanceof Promise) return result.then((r) => {
					if (entry) entry.issues = r.issues.length ? cloneIssues(r.issues) : NO_ISSUES;
					return r;
				});
				if (entry) entry.issues = result.issues.length ? cloneIssues(result.issues) : NO_ISSUES;
				return result;
			};
			inst._zod.parse = wrapped;
			if (inst._zod.run === base) inst._zod.run = wrapped;
		});
	}
};
/** The memoizer that gives containers cycle support. `zod` installs it by default; `zod/mini` opts in with `config({ memoizer: memoizer() })`. */
function memoizer() {
	return memo;
}
/** Whether this value is a node a back-edge resolved to before it finished. */
function isBackEdge(ctx, value) {
	const backEdges = ctx[STATE]?.backEdges;
	return backEdges !== void 0 && isRef(value) && backEdges.has(value);
}
// node_modules/zod/v4/locales/en.js
var error = () => {
	const Sizable = {
		string: {
			unit: "characters",
			verb: "to have"
		},
		file: {
			unit: "bytes",
			verb: "to have"
		},
		array: {
			unit: "items",
			verb: "to have"
		},
		set: {
			unit: "items",
			verb: "to have"
		},
		map: {
			unit: "entries",
			verb: "to have"
		}
	};
	function getSizing(origin) {
		return Sizable[origin] ?? null;
	}
	const FormatDictionary = {
		regex: "input",
		email: "email address",
		url: "URL",
		emoji: "emoji",
		uuid: "UUID",
		uuidv4: "UUIDv4",
		uuidv6: "UUIDv6",
		nanoid: "nanoid",
		guid: "GUID",
		cuid: "cuid",
		cuid2: "cuid2",
		ulid: "ULID",
		xid: "XID",
		ksuid: "KSUID",
		datetime: "ISO datetime",
		date: "ISO date",
		time: "ISO time",
		duration: "ISO duration",
		ipv4: "IPv4 address",
		ipv6: "IPv6 address",
		mac: "MAC address",
		cidrv4: "IPv4 range",
		cidrv6: "IPv6 range",
		base64: "base64-encoded string",
		base64url: "base64url-encoded string",
		json_string: "JSON string",
		e164: "E.164 number",
		currency_code: "currency code",
		credit_card: "credit card number",
		iban: "IBAN",
		jwt: "JWT",
		template_literal: "input"
	};
	const TypeDictionary = { nan: "NaN" };
	function getTypeName(type, input) {
		if (type === "number" && typeof input === "number" && !Number.isFinite(input)) return String(input);
		return TypeDictionary[type] ?? type;
	}
	return (issue) => {
		switch (issue.code) {
			case "invalid_type": return `Invalid input: expected ${getTypeName(issue.expected)}, received ${getTypeName(parsedType(issue.input), issue.input)}`;
			case "invalid_value":
				if (issue.values.length === 1) return `Invalid input: expected ${stringifyPrimitive(issue.values[0])}`;
				return `Invalid option: expected one of ${joinValues(issue.values, "|")}`;
			case "too_big": {
				const adj = issue.exact ? "exactly " : issue.inclusive ? "<=" : "<";
				const sizing = getSizing(issue.origin);
				if (sizing) return `Too big: expected ${issue.origin ?? "value"} to have ${adj}${issue.maximum.toString()} ${sizing.unit ?? "elements"}`;
				return `Too big: expected ${issue.origin ?? "value"} to be ${adj}${issue.maximum.toString()}`;
			}
			case "too_small": {
				const adj = issue.exact ? "exactly " : issue.inclusive ? ">=" : ">";
				const sizing = getSizing(issue.origin);
				if (sizing) return `Too small: expected ${issue.origin} to have ${adj}${issue.minimum.toString()} ${sizing.unit}`;
				return `Too small: expected ${issue.origin} to be ${adj}${issue.minimum.toString()}`;
			}
			case "invalid_format": {
				const _issue = issue;
				if (_issue.format === "starts_with") return `Invalid string: must start with "${_issue.prefix}"`;
				if (_issue.format === "ends_with") return `Invalid string: must end with "${_issue.suffix}"`;
				if (_issue.format === "includes") return `Invalid string: must include "${_issue.includes}"`;
				if (_issue.format === "regex") return `Invalid string: must match pattern ${_issue.pattern}`;
				return `Invalid ${FormatDictionary[_issue.format] ?? issue.format}`;
			}
			case "not_multiple_of": return `Invalid number: must be a multiple of ${issue.divisor}`;
			case "unrecognized_keys": return `Unrecognized key${issue.keys.length > 1 ? "s" : ""}: ${joinValues(issue.keys, ", ")}`;
			case "invalid_key": return `Invalid key in ${issue.origin}`;
			case "invalid_union":
				if (issue.options && Array.isArray(issue.options) && issue.options.length > 0) return `Invalid discriminator value. Expected ${issue.options.map((o) => `'${o}'`).join(" | ")}`;
				if (issue.inclusive === false) return "Invalid input: more than one option matched";
				return "Invalid input";
			case "invalid_element": return `Invalid value in ${issue.origin}`;
			default: return `Invalid input`;
		}
	};
};
function en_default() {
	return { localeError: error() };
}
// node_modules/zod/v4/core/registries.js
var _a;
var $ZodRegistry = class {
	constructor() {
		this._map = /* @__PURE__ */ new WeakMap();
		this._idmap = /* @__PURE__ */ new Map();
	}
	add(schema, ..._meta) {
		const meta = _meta[0];
		this._map.set(schema, meta);
		if (meta && typeof meta === "object" && "id" in meta) this._idmap.set(meta.id, schema);
		return this;
	}
	clear() {
		this._map = /* @__PURE__ */ new WeakMap();
		this._idmap = /* @__PURE__ */ new Map();
		return this;
	}
	remove(schema) {
		const meta = this._map.get(schema);
		if (meta && typeof meta === "object" && "id" in meta) this._idmap.delete(meta.id);
		this._map.delete(schema);
		return this;
	}
	get(schema) {
		const p = schema._zod.parent;
		if (p) {
			const pm = { ...this.get(p) ?? {} };
			delete pm.id;
			const f = {
				...pm,
				...this._map.get(schema)
			};
			return Object.keys(f).length ? f : void 0;
		}
		return this._map.get(schema);
	}
	has(schema) {
		return this._map.has(schema);
	}
};
function registry() {
	return new $ZodRegistry();
}
(_a = globalThis).__zod_globalRegistry ?? (_a.__zod_globalRegistry = registry());
var globalRegistry = globalThis.__zod_globalRegistry;
// node_modules/zod/v4/core/api.js
function snapshotChecks(def) {
	if (def.checks) def.checks = [...def.checks];
	return def;
}
// @__NO_SIDE_EFFECTS__
function _string(Class, params) {
	return new Class(snapshotChecks({
		type: "string",
		...normalizeParams(params)
	}));
}
// @__NO_SIDE_EFFECTS__
function _email(Class, params) {
	return new Class({
		type: "string",
		format: "email",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _guid(Class, params) {
	return new Class({
		type: "string",
		format: "guid",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _uuid(Class, params) {
	return new Class({
		type: "string",
		format: "uuid",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _uuidv4(Class, params) {
	return new Class({
		type: "string",
		format: "uuid",
		check: "string_format",
		abort: false,
		version: "v4",
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _uuidv6(Class, params) {
	return new Class({
		type: "string",
		format: "uuid",
		check: "string_format",
		abort: false,
		version: "v6",
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _uuidv7(Class, params) {
	return new Class({
		type: "string",
		format: "uuid",
		check: "string_format",
		abort: false,
		version: "v7",
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _url(Class, params) {
	return new Class({
		type: "string",
		format: "url",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _emoji(Class, params) {
	return new Class({
		type: "string",
		format: "emoji",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _nanoid(Class, params) {
	return new Class({
		type: "string",
		format: "nanoid",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
/**
* @deprecated CUID v1 is deprecated by its authors due to information leakage
* (timestamps embedded in the id). Use {@link _cuid2} instead.
* See https://github.com/paralleldrive/cuid.
*/
// @__NO_SIDE_EFFECTS__
function _cuid(Class, params) {
	return new Class({
		type: "string",
		format: "cuid",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _cuid2(Class, params) {
	return new Class({
		type: "string",
		format: "cuid2",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _ulid(Class, params) {
	return new Class({
		type: "string",
		format: "ulid",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _xid(Class, params) {
	return new Class({
		type: "string",
		format: "xid",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _ksuid(Class, params) {
	return new Class({
		type: "string",
		format: "ksuid",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _ipv4(Class, params) {
	return new Class({
		type: "string",
		format: "ipv4",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _ipv6(Class, params) {
	return new Class({
		type: "string",
		format: "ipv6",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _cidrv4(Class, params) {
	return new Class({
		type: "string",
		format: "cidrv4",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _cidrv6(Class, params) {
	return new Class({
		type: "string",
		format: "cidrv6",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _base64(Class, params) {
	return new Class({
		type: "string",
		format: "base64",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _base64url(Class, params) {
	return new Class({
		type: "string",
		format: "base64url",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _e164(Class, params) {
	return new Class({
		type: "string",
		format: "e164",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _jwt(Class, params) {
	return new Class({
		type: "string",
		format: "jwt",
		check: "string_format",
		abort: false,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _isoDateTime(Class, params) {
	return new Class({
		type: "string",
		format: "datetime",
		check: "string_format",
		offset: false,
		local: false,
		precision: null,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _isoDate(Class, params) {
	return new Class({
		type: "string",
		format: "date",
		check: "string_format",
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _isoTime(Class, params) {
	return new Class({
		type: "string",
		format: "time",
		check: "string_format",
		precision: null,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _isoDuration(Class, params) {
	return new Class({
		type: "string",
		format: "duration",
		check: "string_format",
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _number(Class, params) {
	return new Class(snapshotChecks({
		type: "number",
		checks: [],
		...normalizeParams(params)
	}));
}
// @__NO_SIDE_EFFECTS__
function _int(Class, params) {
	return new Class({
		type: "number",
		check: "number_format",
		abort: false,
		format: "safeint",
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _boolean(Class, params) {
	return new Class({
		type: "boolean",
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _unknown(Class) {
	return new Class({ type: "unknown" });
}
// @__NO_SIDE_EFFECTS__
function _never(Class, params) {
	return new Class({
		type: "never",
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _lt(value, params) {
	return new $ZodCheckLessThan({
		check: "less_than",
		...normalizeParams(params),
		value,
		inclusive: false
	});
}
// @__NO_SIDE_EFFECTS__
function _lte(value, params) {
	return new $ZodCheckLessThan({
		check: "less_than",
		...normalizeParams(params),
		value,
		inclusive: true
	});
}
// @__NO_SIDE_EFFECTS__
function _gt(value, params) {
	return new $ZodCheckGreaterThan({
		check: "greater_than",
		...normalizeParams(params),
		value,
		inclusive: false
	});
}
// @__NO_SIDE_EFFECTS__
function _gte(value, params) {
	return new $ZodCheckGreaterThan({
		check: "greater_than",
		...normalizeParams(params),
		value,
		inclusive: true
	});
}
// @__NO_SIDE_EFFECTS__
function _multipleOf(value, params) {
	return new $ZodCheckMultipleOf({
		check: "multiple_of",
		...normalizeParams(params),
		value
	});
}
// @__NO_SIDE_EFFECTS__
function _maxLength(maximum, params) {
	return new $ZodCheckMaxLength({
		check: "max_length",
		...normalizeParams(params),
		maximum
	});
}
// @__NO_SIDE_EFFECTS__
function _minLength(minimum, params) {
	return new $ZodCheckMinLength({
		check: "min_length",
		...normalizeParams(params),
		minimum
	});
}
// @__NO_SIDE_EFFECTS__
function _length(length, params) {
	return new $ZodCheckLengthEquals({
		check: "length_equals",
		...normalizeParams(params),
		length
	});
}
// @__NO_SIDE_EFFECTS__
function _regex(pattern, params) {
	return new $ZodCheckRegex({
		check: "string_format",
		format: "regex",
		...normalizeParams(params),
		pattern
	});
}
// @__NO_SIDE_EFFECTS__
function _lowercase(params) {
	return new $ZodCheckLowerCase({
		check: "string_format",
		format: "lowercase",
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _uppercase(params) {
	return new $ZodCheckUpperCase({
		check: "string_format",
		format: "uppercase",
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _includes(includes, params) {
	return new $ZodCheckIncludes({
		check: "string_format",
		format: "includes",
		...normalizeParams(params),
		includes
	});
}
// @__NO_SIDE_EFFECTS__
function _startsWith(prefix, params) {
	return new $ZodCheckStartsWith({
		check: "string_format",
		format: "starts_with",
		...normalizeParams(params),
		prefix
	});
}
// @__NO_SIDE_EFFECTS__
function _endsWith(suffix, params) {
	return new $ZodCheckEndsWith({
		check: "string_format",
		format: "ends_with",
		...normalizeParams(params),
		suffix
	});
}
// @__NO_SIDE_EFFECTS__
function _overwrite(tx) {
	return new $ZodCheckOverwrite({
		check: "overwrite",
		tx
	});
}
// @__NO_SIDE_EFFECTS__
function _normalize(form) {
	return /* @__PURE__ */ _overwrite((input) => input.normalize(form));
}
// @__NO_SIDE_EFFECTS__
function _trim() {
	return /* @__PURE__ */ _overwrite((input) => input.trim());
}
// @__NO_SIDE_EFFECTS__
function _toLowerCase() {
	return /* @__PURE__ */ _overwrite((input) => input.toLowerCase());
}
// @__NO_SIDE_EFFECTS__
function _toUpperCase() {
	return /* @__PURE__ */ _overwrite((input) => input.toUpperCase());
}
// @__NO_SIDE_EFFECTS__
function _slugify() {
	return /* @__PURE__ */ _overwrite((input) => slugify(input));
}
// @__NO_SIDE_EFFECTS__
function _array(Class, element, params) {
	return new Class({
		type: "array",
		element,
		...normalizeParams(params)
	});
}
// @__NO_SIDE_EFFECTS__
function _refine(Class, fn, _params) {
	return new Class({
		type: "custom",
		check: "custom",
		fn,
		...normalizeParams(_params)
	});
}
// @__NO_SIDE_EFFECTS__
function _superRefine(fn, params) {
	const ch = /* @__PURE__ */ _check((payload) => {
		payload.addIssue = (issue$2) => {
			if (typeof issue$2 === "string") payload.issues.push(issue(issue$2, payload.value, ch._zod.def));
			else {
				const _issue = issue$2;
				if (_issue.fatal) _issue.continue = false;
				_issue.code ?? (_issue.code = "custom");
				if (!("input" in _issue)) _issue.input = payload.value;
				_issue.inst ?? (_issue.inst = ch);
				_issue.continue ?? (_issue.continue = !ch._zod.def.abort);
				payload.issues.push(issue(_issue));
			}
		};
		return fn(payload.value, payload);
	}, params);
	return ch;
}
// @__NO_SIDE_EFFECTS__
function _check(fn, params) {
	const ch = new $ZodCheck({
		check: "custom",
		...normalizeParams(params)
	});
	ch._zod.check = fn;
	return ch;
}
// node_modules/zod/v4/core/to-json-schema.js
function assignProps(target, ...sources) {
	for (const source of sources) for (const key of Reflect.ownKeys(source)) if (Object.prototype.propertyIsEnumerable.call(source, key)) assignProp(target, key, source[key]);
	return target;
}
function initializeContext(params) {
	let target = params?.target ?? "draft-2020-12";
	if (target === "draft-4") target = "draft-04";
	if (target === "draft-7") target = "draft-07";
	return {
		processors: params.processors ?? {},
		metadataRegistry: params?.metadata ?? globalRegistry,
		target,
		unrepresentable: params?.unrepresentable ?? "throw",
		override: params?.override ?? (() => {}),
		io: params?.io ?? "output",
		counter: 0,
		seen: /* @__PURE__ */ new Map(),
		sharedDefsExtractedFor: void 0,
		sharedEmitDoneFor: void 0,
		cycles: params?.cycles ?? "ref",
		reused: params?.reused ?? "inline",
		intersections: [],
		deferred: [],
		external: params?.external ?? void 0
	};
}
/**
* Applies the `unrepresentable` setting at a site that has no JSON Schema equivalent. Throws
* `message` unless the setting (or the handler's return value) says otherwise. Returns `true` if a
* custom JSON Schema was written into `json`, in which case the caller must not write its own.
*/
function handleUnrepresentable(schema, ctx, json, params, message) {
	const result = typeof ctx.unrepresentable === "function" ? ctx.unrepresentable({
		zodSchema: schema,
		path: params.path,
		message
	}) : ctx.unrepresentable;
	if (result === "any") return false;
	if (result === void 0 || result === "throw") throw new Error(message);
	Object.assign(json, result);
	return true;
}
function processSchema(schema, ctx, _params = {
	path: [],
	schemaPath: []
}) {
	var _a;
	const def = schema._zod.def;
	const seen = ctx.seen.get(schema);
	if (seen) {
		seen.count++;
		if (_params.schemaPath.includes(schema)) seen.cycle = _params.path;
		return seen.schema;
	}
	const result = {
		schema: {},
		count: 1,
		cycle: void 0,
		path: _params.path
	};
	ctx.seen.set(schema, result);
	ctx.sharedDefsExtractedFor = void 0;
	ctx.sharedEmitDoneFor = void 0;
	const overrideSchema = schema._zod.toJSONSchema?.();
	if (overrideSchema) result.schema = overrideSchema;
	else {
		const params = {
			..._params,
			schemaPath: [..._params.schemaPath, schema],
			path: _params.path
		};
		if (schema._zod.processJSONSchema) schema._zod.processJSONSchema(ctx, result.schema, params);
		else {
			const _json = result.schema;
			const processor = ctx.processors[def.type];
			if (!processor) throw new Error(`[toJSONSchema]: Non-representable type encountered: ${def.type}`);
			processor(schema, ctx, _json, params);
		}
		const parent = schema._zod.parent;
		if (parent) {
			if (!result.ref) result.ref = parent;
			processSchema(parent, ctx, params);
			ctx.seen.get(parent).isParent = true;
		}
	}
	const meta = ctx.metadataRegistry.get(schema);
	if (meta) assignProps(result.schema, meta);
	if (ctx.io === "input" && isTransforming(schema)) {
		delete result.schema.examples;
		delete result.schema.default;
	}
	if (ctx.io === "input" && "_prefault" in result.schema) (_a = result.schema).default ?? (_a.default = result.schema._prefault);
	delete result.schema._prefault;
	return ctx.seen.get(schema).schema;
}
function encodeJSONPointerSegment(segment) {
	return segment.replace(/~/g, "~0").replace(/\//g, "~1");
}
function extractDefs(ctx, schema) {
	const root = ctx.seen.get(schema);
	if (!root) throw new Error("Unprocessed schema. This is a bug in Zod.");
	if (ctx.external && ctx.sharedDefsExtractedFor === ctx.external) return;
	const idToSchema = /* @__PURE__ */ new Map();
	for (const entry of ctx.seen.entries()) {
		const id = ctx.metadataRegistry.get(entry[0])?.id;
		if (id) {
			const existing = idToSchema.get(id);
			if (existing && existing !== entry[0]) throw new Error(`Duplicate schema id "${id}" detected during JSON Schema conversion. Two different schemas cannot share the same id when converted together.`);
			idToSchema.set(id, entry[0]);
		}
	}
	const makeURI = (entry) => {
		const defsSegment = ctx.target === "draft-2020-12" ? "$defs" : "definitions";
		if (ctx.external) {
			const externalId = ctx.external.registry.get(entry[0])?.id;
			const uriGenerator = ctx.external.uri ?? ((id) => id);
			if (externalId) return { ref: uriGenerator(externalId) };
			const id = entry[1].defId ?? entry[1].schema.id ?? `schema${ctx.counter++}`;
			entry[1].defId = id;
			return {
				defId: id,
				ref: `${uriGenerator("__shared")}#/${defsSegment}/${encodeJSONPointerSegment(id)}`
			};
		}
		const uriPrefix = `#`;
		const defUriPrefix = `${uriPrefix}/${defsSegment}/`;
		if (entry[1] === root && !entry[1].schema.id) return { ref: uriPrefix };
		const defId = entry[1].schema.id ?? `__schema${ctx.counter++}`;
		return {
			defId,
			ref: defUriPrefix + encodeJSONPointerSegment(defId)
		};
	};
	const extractToDef = (entry) => {
		if (entry[1].schema.$ref) return;
		const seen = entry[1];
		const { ref, defId } = makeURI(entry);
		seen.def = { ...seen.schema };
		if (defId) seen.defId = defId;
		const schema = seen.schema;
		for (const key in schema) delete schema[key];
		schema.$ref = ref;
	};
	if (ctx.cycles === "throw") for (const entry of ctx.seen.entries()) {
		const seen = entry[1];
		if (seen.cycle) throw new Error(`Cycle detected: #/${seen.cycle?.join("/")}/<root>

Set the \`cycles\` parameter to \`"ref"\` to resolve cyclical schemas with defs.`);
	}
	for (const entry of ctx.seen.entries()) {
		const seen = entry[1];
		if (schema === entry[0]) {
			extractToDef(entry);
			continue;
		}
		if (ctx.external) {
			const ext = ctx.external.registry.get(entry[0])?.id;
			if (schema !== entry[0] && ext) {
				extractToDef(entry);
				continue;
			}
		}
		if (ctx.metadataRegistry.get(entry[0])?.id) {
			extractToDef(entry);
			continue;
		}
		if (seen.cycle) {
			extractToDef(entry);
			continue;
		}
		if (seen.count > 1) {
			if (ctx.reused === "ref") extractToDef(entry);
		}
	}
	if (ctx.external) ctx.sharedDefsExtractedFor = ctx.external;
}
/** Rewrites `anyOf: [{type: "a"}, {type: "b"}]` to `type: ["a", "b"]`, which every JSON Schema draft treats as equivalent and most consumers render far better for the nullable case. Only branches that are a bare type assertion qualify — anything carrying a constraint, `$ref`, `const` or metadata is left alone. Runs after `flattenRef`, so a branch an override decorated or `$defs` extraction turned into a `$ref` is no longer bare and correctly stays in `anyOf`. `oneOf` is excluded: `integer` and `number` overlap, so "exactly one" and "at least one" are not the same there. OpenAPI 3.0 is excluded: its `type` must be a single string. */
function compactTypeUnion(schema) {
	const options = schema.anyOf;
	if (!Array.isArray(options) || options.length === 0 || schema.type !== void 0) return;
	const types = [];
	for (const option of options) {
		if (!option || typeof option !== "object") return;
		compactTypeUnion(option);
		const keys = Object.keys(option);
		if (keys.length !== 1 || keys[0] !== "type") return;
		const type = option.type;
		for (const member of Array.isArray(type) ? type : [type]) {
			if (typeof member !== "string") return;
			if (!types.includes(member)) types.push(member);
		}
	}
	delete schema.anyOf;
	schema.type = types.length === 1 ? types[0] : types;
}
/** Keywords `foldIntersection` knows how to combine. Anything else — `$ref`, `patternProperties`,
* an annotation like `description` — makes a member unfoldable, so a constraint this does not
* understand leaves the `allOf` alone instead of being silently dropped or misattributed. */
var FOLDABLE_KEYS = /* @__PURE__ */ new Set([
	"type",
	"properties",
	"required",
	"additionalProperties"
]);
var UNION_KEYS = ["oneOf", "anyOf"];
/** A member's constraint on a key it does not declare itself. A `catchall` states one; `false`, an absent `additionalProperties`, and the empty schema a loose object emits state nothing. */
function undeclaredConstraint(member) {
	const extra = member.additionalProperties;
	if (extra === void 0 || extra === false || typeof extra !== "object" || extra === null) return null;
	return Object.keys(extra).length ? extra : null;
}
/** Combines object members into the single object they describe together, or returns `null` if any of them carries a keyword outside {@link FOLDABLE_KEYS}. */
function foldObjects(members) {
	const objects = [];
	for (const member of members) {
		if (typeof member !== "object" || member.type !== "object") return null;
		for (const key in member) if (!FOLDABLE_KEYS.has(key)) return null;
		objects.push(member);
	}
	const properties = {};
	const required = /* @__PURE__ */ new Set();
	for (const object of objects) {
		for (const key in object.properties) {
			if (Object.prototype.hasOwnProperty.call(properties, key)) continue;
			const parts = [];
			for (const other of objects) {
				const part = other.properties?.[key] ?? undeclaredConstraint(other);
				if (part === null || part === void 0) continue;
				if (!parts.some((seen) => JSON.stringify(seen) === JSON.stringify(part))) parts.push(part);
			}
			assignProp(properties, key, parts.length === 1 ? parts[0] : foldObjects(parts) ?? { allOf: parts });
		}
		for (const key of object.required ?? []) required.add(key);
	}
	const folded = {
		type: "object",
		properties
	};
	if (required.size) folded.required = [...required];
	if (objects.every((object) => object.additionalProperties === false)) folded.additionalProperties = false;
	else {
		const constraints = [];
		for (const object of objects) {
			const constraint = undeclaredConstraint(object);
			if (constraint && !constraints.some((seen) => JSON.stringify(seen) === JSON.stringify(constraint))) constraints.push(constraint);
		}
		if (constraints.length === 1) folded.additionalProperties = constraints[0];
		else if (constraints.length > 1) folded.additionalProperties = { allOf: constraints };
	}
	return folded;
}
/** `additionalProperties` in an `allOf` member sees only that member's own `properties`, so two
* closed object members reject each other's keys and the schema validates nothing. Zod's parser
* pools the key sets instead — `handleIntersectionResults` reports a key as unrecognized only when
* *every* side rejects it — so the emitted schema has to pool them too, and folding the members
* into one object is the encoding that says so on every target.
*
* This runs from `finalize`, after `extractDefs`, which is what keeps it clear of the `$ref`
* machinery: a member extracted into `$defs` is already a `$ref` by now and declines to fold, so it
* keeps its reference and its own closedness rather than being inlined as a stale copy. */
function foldIntersection(json) {
	const allOf = json.allOf;
	if (!Array.isArray(allOf) || allOf.length < 2) return;
	for (const key of FOLDABLE_KEYS) if (key in json) return;
	const unions = allOf.filter((m) => UNION_KEYS.some((k) => Array.isArray(m[k])));
	let folded = null;
	if (!unions.length) folded = foldObjects(allOf);
	else {
		const union = unions[0];
		const keyword = UNION_KEYS.find((k) => Array.isArray(union[k]));
		if (Object.keys(union).length !== 1) return;
		const rest = allOf.filter((m) => m !== union);
		const branches = union[keyword].map((branch) => foldObjects([...rest, branch]));
		if (branches.some((b) => !b)) return;
		folded = { [keyword]: branches };
	}
	if (!folded) return;
	delete json.allOf;
	assignProps(json, folded);
}
function finalize(ctx, schema) {
	const root = ctx.seen.get(schema);
	if (!root) throw new Error("Unprocessed schema. This is a bug in Zod.");
	const flattenRef = (zodSchema) => {
		const seen = ctx.seen.get(zodSchema);
		if (seen.ref === null) return;
		const schema = seen.def ?? seen.schema;
		const _cached = { ...schema };
		const ref = seen.ref;
		seen.ref = null;
		if (ref) {
			flattenRef(ref);
			const refSeen = ctx.seen.get(ref);
			const refSchema = refSeen.schema;
			if (refSchema.$ref && (ctx.target === "draft-07" || ctx.target === "draft-04" || ctx.target === "openapi-3.0")) {
				schema.allOf = schema.allOf ?? [];
				schema.allOf.push(refSchema);
			} else assignProps(schema, refSchema);
			assignProps(schema, _cached);
			if (zodSchema._zod.parent === ref) for (const key in schema) {
				if (key === "$ref" || key === "allOf") continue;
				if (!(key in _cached)) delete schema[key];
			}
			if (refSchema.$ref && refSeen.def) for (const key in schema) {
				if (key === "$ref" || key === "allOf") continue;
				if (key in refSeen.def && JSON.stringify(schema[key]) === JSON.stringify(refSeen.def[key])) delete schema[key];
			}
		}
		const parent = zodSchema._zod.parent;
		if (parent && parent !== ref) {
			flattenRef(parent);
			const parentSeen = ctx.seen.get(parent);
			if (parentSeen?.schema.$ref) {
				schema.$ref = parentSeen.schema.$ref;
				if (parentSeen.def) for (const key in schema) {
					if (key === "$ref" || key === "allOf") continue;
					if (key in parentSeen.def && JSON.stringify(schema[key]) === JSON.stringify(parentSeen.def[key])) delete schema[key];
				}
			}
		}
		ctx.override({
			zodSchema,
			jsonSchema: schema,
			path: seen.path ?? []
		});
	};
	if (!ctx.external || ctx.sharedEmitDoneFor !== ctx.external) {
		for (const entry of [...ctx.seen.entries()].reverse()) flattenRef(entry[0]);
		if (ctx.target !== "openapi-3.0") for (const entry of ctx.seen.entries()) compactTypeUnion(entry[1].def ?? entry[1].schema);
		for (const rewrite of ctx.deferred) rewrite();
		if (ctx.intersections.length) {
			const carriers = /* @__PURE__ */ new Map();
			for (const seen of ctx.seen.values()) for (const json of [seen.schema, seen.def]) {
				const allOf = json?.allOf;
				if (!Array.isArray(allOf)) continue;
				const existing = carriers.get(allOf);
				if (existing) existing.push(json);
				else carriers.set(allOf, [json]);
			}
			for (const allOf of ctx.intersections) for (const json of carriers.get(allOf) ?? []) foldIntersection(json);
		}
	}
	const result = {};
	if (ctx.target === "draft-2020-12") result.$schema = "https://json-schema.org/draft/2020-12/schema";
	else if (ctx.target === "draft-07") result.$schema = "http://json-schema.org/draft-07/schema#";
	else if (ctx.target === "draft-04") result.$schema = "http://json-schema.org/draft-04/schema#";
	else if (ctx.target === "openapi-3.0") {}
	if (ctx.external?.uri) {
		const id = ctx.external.registry.get(schema)?.id;
		if (!id) throw new Error("Schema is missing an `id` property");
		result.$id = ctx.external.uri(id);
	}
	assignProps(result, root.defId ? root.schema : root.def ?? root.schema);
	const rootMetaId = ctx.metadataRegistry.get(schema)?.id;
	if (rootMetaId !== void 0 && result.id === rootMetaId) delete result.id;
	const defs = ctx.external?.defs ?? {};
	if (!ctx.external || ctx.sharedEmitDoneFor !== ctx.external) for (const entry of ctx.seen.entries()) {
		const seen = entry[1];
		if (seen.def && seen.defId) {
			if (seen.def.id === seen.defId) delete seen.def.id;
			assignProp(defs, seen.defId, seen.def);
		}
	}
	if (ctx.external) ctx.sharedEmitDoneFor = ctx.external;
	if (ctx.external) {} else if (Object.keys(defs).length > 0) {
		if (ctx.target === "draft-2020-12") result.$defs = defs;
		else result.definitions = defs;
	}
	try {
		const finalized = JSON.parse(JSON.stringify(result));
		Object.defineProperty(finalized, "~standard", {
			value: {
				...schema["~standard"],
				jsonSchema: {
					input: createStandardJSONSchemaMethod(schema, "input", ctx.processors),
					output: createStandardJSONSchemaMethod(schema, "output", ctx.processors)
				}
			},
			enumerable: false,
			writable: false
		});
		return finalized;
	} catch (_err) {
		throw new Error("Error converting schema to JSON.");
	}
}
function isTransforming(_schema, _ctx) {
	const ctx = _ctx ?? { seen: /* @__PURE__ */ new Set() };
	if (ctx.seen.has(_schema)) return false;
	ctx.seen.add(_schema);
	const def = _schema._zod.def;
	if (def.type === "transform") return true;
	if (def.type === "array") return isTransforming(def.element, ctx);
	if (def.type === "set") return isTransforming(def.valueType, ctx);
	if (def.type === "lazy") return isTransforming(def.getter(), ctx);
	if (def.type === "promise" || def.type === "optional" || def.type === "nonoptional" || def.type === "nullable" || def.type === "readonly" || def.type === "default" || def.type === "prefault" || def.type === "catch") return isTransforming(def.innerType, ctx);
	if (def.type === "intersection") return isTransforming(def.left, ctx) || isTransforming(def.right, ctx);
	if (def.type === "record" || def.type === "map") return isTransforming(def.keyType, ctx) || isTransforming(def.valueType, ctx);
	if (def.type === "pipe") {
		if (_schema._zod.traits.has("$ZodCodec")) return true;
		return isTransforming(def.in, ctx) || isTransforming(def.out, ctx);
	}
	if (def.type === "object") {
		for (const key in def.shape) if (isTransforming(def.shape[key], ctx)) return true;
		return false;
	}
	if (def.type === "union") {
		for (const option of def.options) if (isTransforming(option, ctx)) return true;
		return false;
	}
	if (def.type === "tuple") {
		for (const item of def.items) if (isTransforming(item, ctx)) return true;
		if (def.rest && isTransforming(def.rest, ctx)) return true;
		return false;
	}
	return false;
}
/**
* Creates a toJSONSchema method for a schema instance.
* This encapsulates the logic of initializing context, processing, extracting defs, and finalizing.
*/
var createToJSONSchemaMethod = (schema, processors = {}) => (params) => {
	const ctx = initializeContext({
		...params,
		processors
	});
	processSchema(schema, ctx);
	extractDefs(ctx, schema);
	return finalize(ctx, schema);
};
var createStandardJSONSchemaMethod = (schema, io, processors = {}) => (params) => {
	const { libraryOptions, target } = params ?? {};
	const ctx = initializeContext({
		...libraryOptions ?? {},
		target,
		io,
		processors
	});
	processSchema(schema, ctx);
	extractDefs(ctx, schema);
	return finalize(ctx, schema);
};
// node_modules/zod/v4/core/json-schema-processors.js
var narrowMin = (agg, key, value) => {
	if (agg[key] === void 0 || value > agg[key]) agg[key] = value;
};
var narrowMax = (agg, key, value) => {
	if (agg[key] === void 0 || value < agg[key]) agg[key] = value;
};
var narrowBoth = (agg, value) => {
	narrowMin(agg, "minimum", value);
	narrowMax(agg, "maximum", value);
};
var addDivisor = (agg, value) => {
	agg.multipleOf ?? (agg.multipleOf = []);
	if (!agg.multipleOf.includes(value)) agg.multipleOf.push(value);
};
var addPattern = (agg, pattern) => {
	agg.patterns ?? (agg.patterns = /* @__PURE__ */ new Set());
	agg.patterns.add(pattern);
};
var intersectMime = (agg, mime) => {
	agg.mime = agg.mime ? agg.mime.filter((m) => mime.includes(m)) : [...mime];
};
var setFormat = (agg, format) => {
	agg.format = format;
	if (format.includes("int")) agg.isInt = true;
};
var minContributor = (agg, def) => narrowMin(agg, "minimum", def.minimum);
var maxContributor = (agg, def) => narrowMax(agg, "maximum", def.maximum);
var formatContributor = (ranges) => (agg, def) => {
	setFormat(agg, def.format);
	const [minimum, maximum] = ranges[def.format];
	narrowMin(agg, "minimum", minimum);
	narrowMax(agg, "maximum", maximum);
};
var contributors = {
	greater_than: (agg, def) => narrowMin(agg, def.inclusive ? "minimum" : "exclusiveMinimum", def.value),
	less_than: (agg, def) => narrowMax(agg, def.inclusive ? "maximum" : "exclusiveMaximum", def.value),
	multiple_of: (agg, def) => addDivisor(agg, def.value),
	number_format: formatContributor(NUMBER_FORMAT_RANGES),
	bigint_format: formatContributor(BIGINT_FORMAT_RANGES),
	min_length: minContributor,
	max_length: maxContributor,
	length_equals: (agg, def) => narrowBoth(agg, def.length),
	min_size: minContributor,
	max_size: maxContributor,
	size_equals: (agg, def) => narrowBoth(agg, def.size),
	string_format: (agg, def) => {
		setFormat(agg, def.format);
		if (def.pattern) addPattern(agg, def.pattern);
		if (def.format === "base64" || def.format === "base64url") agg.contentEncoding = def.format;
		if (def.local || def.precision === -1) agg.laxFormat = true;
	},
	mime_type: (agg, def) => intersectMime(agg, def.mime)
};
function aggregateChecks(schema) {
	const agg = {};
	const def = schema._zod.def;
	const list = schema._zod.traits.has("$ZodCheck") ? [schema, ...def.checks ?? []] : def.checks ?? [];
	for (const ch of list) contributors[ch._zod.def.check]?.(agg, ch._zod.def);
	const bag = schema._zod.bag;
	if (bag.minimum !== void 0) narrowMin(agg, "minimum", bag.minimum);
	if (bag.exclusiveMinimum !== void 0) narrowMin(agg, "exclusiveMinimum", bag.exclusiveMinimum);
	if (bag.maximum !== void 0) narrowMax(agg, "maximum", bag.maximum);
	if (bag.exclusiveMaximum !== void 0) narrowMax(agg, "exclusiveMaximum", bag.exclusiveMaximum);
	if (bag.multipleOf !== void 0) addDivisor(agg, bag.multipleOf);
	if (bag.format !== void 0) {
		agg.format ?? (agg.format = bag.format);
		if (bag.format.includes("int")) agg.isInt = true;
	}
	if (bag.mime) intersectMime(agg, bag.mime);
	for (const pattern of bag.patterns ?? []) addPattern(agg, pattern);
	return agg;
}
var formatMap = {
	guid: "uuid",
	url: "uri",
	datetime: "date-time",
	json_string: "json-string",
	regex: ""
};
var exactPatterns = /* @__PURE__ */ new Map([[base64Charset, base64], [base64urlCharset, base64url]]);
var exactPattern = (p) => exactPatterns.get(p) ?? p;
var stringProcessor = (schema, ctx, _json, _params) => {
	const json = _json;
	json.type = "string";
	const { minimum, maximum, format, patterns, contentEncoding, laxFormat } = aggregateChecks(schema);
	if (typeof minimum === "number") json.minLength = minimum;
	if (typeof maximum === "number") json.maxLength = maximum;
	if (format) {
		json.format = formatMap[format] ?? format;
		if (json.format === "") delete json.format;
		if (format === "time" || laxFormat) delete json.format;
	}
	if (contentEncoding) json.contentEncoding = contentEncoding;
	if (patterns && patterns.size > 0) {
		const patternList = [...patterns].map(exactPattern);
		if (patternList.length === 1) json.pattern = patternList[0].source;
		else if (patternList.length > 1) json.allOf = [...patternList.map((regex) => ({
			...ctx.target === "draft-07" || ctx.target === "draft-04" || ctx.target === "openapi-3.0" ? { type: "string" } : {},
			pattern: regex.source
		}))];
	}
};
var numberProcessor = (schema, ctx, _json, params) => {
	const json = _json;
	const { minimum, maximum, multipleOf, exclusiveMaximum, exclusiveMinimum, isInt } = aggregateChecks(schema);
	json.type = isInt ? "integer" : "number";
	const exMin = typeof exclusiveMinimum === "number" && exclusiveMinimum >= (minimum ?? Number.NEGATIVE_INFINITY);
	const exMax = typeof exclusiveMaximum === "number" && exclusiveMaximum <= (maximum ?? Number.POSITIVE_INFINITY);
	const legacy = ctx.target === "draft-04" || ctx.target === "openapi-3.0";
	if (exMin) {
		if (legacy) {
			json.minimum = exclusiveMinimum;
			json.exclusiveMinimum = true;
		} else json.exclusiveMinimum = exclusiveMinimum;
	} else if (typeof minimum === "number") json.minimum = minimum;
	if (exMax) {
		if (legacy) {
			json.maximum = exclusiveMaximum;
			json.exclusiveMaximum = true;
		} else json.exclusiveMaximum = exclusiveMaximum;
	} else if (typeof maximum === "number") json.maximum = maximum;
	if (multipleOf) {
		const divisors = /* @__PURE__ */ new Set();
		for (const divisor of multipleOf) if (Number.isFinite(divisor) && divisor !== 0) divisors.add(Math.abs(divisor));
		else handleUnrepresentable(schema, ctx, json, params, `A multipleOf divisor of ${divisor} cannot be represented in JSON Schema`);
		const [first, ...rest] = divisors;
		if (first !== void 0) json.multipleOf = first;
		if (rest.length) json.allOf = [...json.allOf ?? [], ...rest.map((m) => ({ multipleOf: m }))];
	}
};
var booleanProcessor = (_schema, _ctx, json, _params) => {
	json.type = "boolean";
};
var neverProcessor = (_schema, _ctx, json, _params) => {
	json.not = {};
};
var enumProcessor = (schema, _ctx, json, _params) => {
	const def = schema._zod.def;
	const values = getEnumValues(def.entries);
	if (values.length === 0) {
		json.not = {};
		return;
	}
	if (values.every((v) => typeof v === "number")) json.type = "number";
	if (values.every((v) => typeof v === "string")) json.type = "string";
	json.enum = values;
};
var literalProcessor = (schema, ctx, json, params) => {
	const def = schema._zod.def;
	if (def.values.length === 0) {
		json.not = {};
		return;
	}
	const vals = [];
	for (const val of def.values) if (val === void 0) {
		if (handleUnrepresentable(schema, ctx, json, params, "Literal `undefined` cannot be represented in JSON Schema")) return;
	} else if (typeof val === "bigint") {
		if (handleUnrepresentable(schema, ctx, json, params, "BigInt literals cannot be represented in JSON Schema")) return;
		vals.push(Number(val));
	} else vals.push(val);
	if (vals.length === 0) {} else if (vals.length === 1) {
		const val = vals[0];
		json.type = val === null ? "null" : typeof val;
		if (ctx.target === "draft-04" || ctx.target === "openapi-3.0") json.enum = [val];
		else json.const = val;
	} else {
		if (vals.every((v) => typeof v === "number")) json.type = "number";
		if (vals.every((v) => typeof v === "string")) json.type = "string";
		if (vals.every((v) => typeof v === "boolean")) json.type = "boolean";
		if (vals.every((v) => v === null)) json.type = "null";
		json.enum = vals;
	}
};
var customProcessor = (schema, ctx, json, params) => {
	handleUnrepresentable(schema, ctx, json, params, "Custom types cannot be represented in JSON Schema");
};
var transformProcessor = (schema, ctx, json, params) => {
	handleUnrepresentable(schema, ctx, json, params, "Transforms cannot be represented in JSON Schema");
};
var arrayProcessor = (schema, ctx, _json, params) => {
	const json = _json;
	const def = schema._zod.def;
	const { minimum, maximum } = aggregateChecks(schema);
	if (typeof minimum === "number") json.minItems = minimum;
	if (typeof maximum === "number") json.maxItems = maximum;
	json.type = "array";
	json.items = processSchema(def.element, ctx, {
		...params,
		path: [...params.path, "items"]
	});
};
function inputOptin(schema) {
	const def = schema._zod.def;
	if (def.type === "pipe" && def.in._zod.traits.has("$ZodTransform")) return inputOptin(def.out);
	if (def.type === "catch") return inputOptin(def.innerType);
	return schema._zod.optin;
}
var objectProcessor = (schema, ctx, _json, params) => {
	const json = _json;
	const def = schema._zod.def;
	const shape = def.shape;
	if (Object.getOwnPropertySymbols(shape).length && handleUnrepresentable(schema, ctx, json, params, "Symbol keys cannot be represented in JSON Schema")) return;
	json.type = "object";
	json.properties = {};
	for (const key in shape) assignProp(json.properties, key, processSchema(shape[key], ctx, {
		...params,
		path: [
			...params.path,
			"properties",
			key
		]
	}));
	const requiredKeys = [];
	for (const key of Object.keys(shape)) {
		const field = def.shape[key];
		if (ctx.io === "input" ? inputOptin(field) === void 0 : field._zod.optout === void 0) requiredKeys.push(key);
	}
	if (requiredKeys.length > 0) json.required = requiredKeys;
	if (def.catchall?._zod.def.type === "never") json.additionalProperties = false;
	else if (!def.catchall) {
		if (ctx.io === "output") json.additionalProperties = false;
	} else if (def.catchall) json.additionalProperties = processSchema(def.catchall, ctx, {
		...params,
		path: [...params.path, "additionalProperties"]
	});
};
var unionProcessor = (schema, ctx, json, params) => {
	const def = schema._zod.def;
	const isExclusive = def.inclusive === false;
	const options = def.options.map((x, i) => processSchema(x, ctx, {
		...params,
		path: [
			...params.path,
			isExclusive ? "oneOf" : "anyOf",
			i
		]
	}));
	if (isExclusive) json.oneOf = options;
	else json.anyOf = options;
};
var intersectionProcessor = (schema, ctx, json, params) => {
	const def = schema._zod.def;
	const a = processSchema(def.left, ctx, {
		...params,
		path: [
			...params.path,
			"allOf",
			0
		]
	});
	const b = processSchema(def.right, ctx, {
		...params,
		path: [
			...params.path,
			"allOf",
			1
		]
	});
	const isSimpleIntersection = (val) => "allOf" in val && Object.keys(val).length === 1;
	const allOf = [...isSimpleIntersection(a) ? a.allOf : [a], ...isSimpleIntersection(b) ? b.allOf : [b]];
	json.allOf = allOf;
	ctx.intersections.push(allOf);
};
var tupleProcessor = (schema, ctx, _json, params) => {
	const json = _json;
	const def = schema._zod.def;
	json.type = "array";
	const prefixPath = ctx.target === "draft-2020-12" ? "prefixItems" : "items";
	const restPath = ctx.target === "draft-2020-12" ? "items" : ctx.target === "openapi-3.0" ? "items" : "additionalItems";
	const prefixItems = def.items.map((x, i) => processSchema(x, ctx, {
		...params,
		path: [
			...params.path,
			prefixPath,
			i
		]
	}));
	const rest = def.rest ? processSchema(def.rest, ctx, {
		...params,
		path: [
			...params.path,
			restPath,
			...ctx.target === "openapi-3.0" ? [def.items.length] : []
		]
	}) : null;
	let minItems = def.items.length;
	while (minItems > 0) {
		const item = def.items[minItems - 1];
		if (!(ctx.io === "input" ? inputOptin(item) !== void 0 : item._zod.optout === "optional")) break;
		minItems--;
	}
	const maxItems = def.items.length;
	const isClosed = !def.rest;
	if (ctx.target === "draft-2020-12") {
		json.prefixItems = prefixItems;
		if (isClosed) json.items = false;
		else if (rest) json.items = rest;
		if (minItems > 0) json.minItems = minItems;
		if (isClosed) json.maxItems = maxItems;
	} else if (ctx.target === "openapi-3.0") {
		json.items = { anyOf: prefixItems };
		if (rest) json.items.anyOf.push(rest);
		if (minItems > 0) json.minItems = minItems;
		if (isClosed) json.maxItems = maxItems;
	} else {
		json.items = prefixItems;
		if (isClosed) json.additionalItems = false;
		else if (rest) json.additionalItems = rest;
		if (minItems > 0) json.minItems = minItems;
		if (isClosed) json.maxItems = maxItems;
	}
	const { minimum, maximum } = aggregateChecks(schema);
	if (typeof minimum === "number") json.minItems = minimum;
	if (typeof maximum === "number") json.maxItems = maximum;
};
var nullableProcessor = (schema, ctx, json, params) => {
	const def = schema._zod.def;
	const inner = processSchema(def.innerType, ctx, params);
	const seen = ctx.seen.get(schema);
	if (ctx.target === "openapi-3.0") {
		seen.ref = def.innerType;
		json.nullable = true;
	} else json.anyOf = [inner, { type: "null" }];
};
var nonoptionalProcessor = (schema, ctx, _json, params) => {
	const def = schema._zod.def;
	processSchema(def.innerType, ctx, params);
	const seen = ctx.seen.get(schema);
	seen.ref = def.innerType;
};
/** Round-trips a default value through JSON so the emitted schema is guaranteed to be valid JSON.
* A BigInt has no reliable encoding, so it goes through `unrepresentable` like any other
* unrepresentable value. Returns a sentinel when the caller must not write a default of its own. */
var UNREPRESENTABLE_DEFAULT = Symbol();
function serializeDefaultValue(value, schema, ctx, json, params) {
	let unrepresentable = false;
	const serialized = JSON.stringify(value, (_, val) => {
		if (typeof val !== "bigint") return val;
		unrepresentable = true;
		return null;
	});
	if (!unrepresentable) return JSON.parse(serialized);
	handleUnrepresentable(schema, ctx, json, params, "BigInt defaults cannot be represented in JSON Schema");
	return UNREPRESENTABLE_DEFAULT;
}
var defaultProcessor = (schema, ctx, json, params) => {
	const def = schema._zod.def;
	processSchema(def.innerType, ctx, params);
	const seen = ctx.seen.get(schema);
	seen.ref = def.innerType;
	const value = serializeDefaultValue(def.defaultValue, schema, ctx, json, params);
	if (value !== UNREPRESENTABLE_DEFAULT) json.default = value;
};
var prefaultProcessor = (schema, ctx, json, params) => {
	const def = schema._zod.def;
	processSchema(def.innerType, ctx, params);
	const seen = ctx.seen.get(schema);
	seen.ref = def.innerType;
	if (ctx.io !== "input") return;
	const value = serializeDefaultValue(def.defaultValue, schema, ctx, json, params);
	if (value !== UNREPRESENTABLE_DEFAULT) json._prefault = value;
};
var catchProcessor = (schema, ctx, json, params) => {
	const def = schema._zod.def;
	processSchema(def.innerType, ctx, params);
	const seen = ctx.seen.get(schema);
	seen.ref = def.innerType;
	let catchValue;
	try {
		catchValue = def.catchValue(void 0);
	} catch {
		handleUnrepresentable(schema, ctx, json, params, "Dynamic catch values are not supported in JSON Schema");
		return;
	}
	json.default = catchValue;
};
var pipeProcessor = (schema, ctx, _json, params) => {
	const def = schema._zod.def;
	const inIsTransform = def.in._zod.traits.has("$ZodTransform");
	const innerType = ctx.io === "input" ? inIsTransform ? def.out : def.in : def.out;
	processSchema(innerType, ctx, params);
	const seen = ctx.seen.get(schema);
	seen.ref = innerType;
};
var readonlyProcessor = (schema, ctx, json, params) => {
	const def = schema._zod.def;
	processSchema(def.innerType, ctx, params);
	const seen = ctx.seen.get(schema);
	seen.ref = def.innerType;
	json.readOnly = true;
};
var optionalProcessor = (schema, ctx, _json, params) => {
	const def = schema._zod.def;
	processSchema(def.innerType, ctx, params);
	const seen = ctx.seen.get(schema);
	seen.ref = def.innerType;
};
// node_modules/zod/v4/classic/errors.js
var _installedErrorProtos = /* @__PURE__ */ new WeakSet([Object.prototype, Error.prototype]);
function _lazyMethod(proto, key, make) {
	Object.defineProperty(proto, key, {
		configurable: true,
		enumerable: false,
		get() {
			const value = make(this);
			Object.defineProperty(this, key, {
				value,
				configurable: true,
				writable: true
			});
			return value;
		},
		set(value) {
			Object.defineProperty(this, key, {
				value,
				configurable: true,
				writable: true
			});
		}
	});
}
var initializer = (inst, issues) => {
	$ZodError.init(inst, issues);
	inst.name = "ZodError";
	const proto = Object.getPrototypeOf(inst);
	if (_installedErrorProtos.has(proto)) return;
	_installedErrorProtos.add(proto);
	_lazyMethod(proto, "format", (self) => (mapper) => formatError(self, mapper));
	_lazyMethod(proto, "flatten", (self) => (mapper) => flattenError(self, mapper));
	_lazyMethod(proto, "addIssue", (self) => (issue) => {
		self.issues.push(issue);
		self.message = JSON.stringify(self.issues, jsonStringifyReplacer, 2);
	});
	_lazyMethod(proto, "addIssues", (self) => (issues) => {
		self.issues.push(...issues);
		self.message = JSON.stringify(self.issues, jsonStringifyReplacer, 2);
	});
	Object.defineProperty(proto, "isEmpty", {
		configurable: true,
		enumerable: false,
		get() {
			return this.issues.length === 0;
		}
	});
};
var ZodRealError = /*@__PURE__*/ $constructor("ZodError", initializer, void 0, { Parent: Error });
// node_modules/zod/v4/classic/parse.js
var parse = /* @__PURE__ */ _parse(ZodRealError);
var parseAsync = /* @__PURE__ */ _parseAsync(ZodRealError);
var safeParse = /* @__PURE__ */ _safeParse(ZodRealError);
var safeParseAsync = /* @__PURE__ */ _safeParseAsync(ZodRealError);
var encode = /* @__PURE__ */ _encode(ZodRealError);
var decode = /* @__PURE__ */ _decode(ZodRealError);
var encodeAsync = /* @__PURE__ */ _encodeAsync(ZodRealError);
var decodeAsync = /* @__PURE__ */ _decodeAsync(ZodRealError);
var safeEncode = /* @__PURE__ */ _safeEncode(ZodRealError);
var safeDecode = /* @__PURE__ */ _safeDecode(ZodRealError);
var safeEncodeAsync = /* @__PURE__ */ _safeEncodeAsync(ZodRealError);
var safeDecodeAsync = /* @__PURE__ */ _safeDecodeAsync(ZodRealError);
// node_modules/zod/v4/classic/schemas.js
function _ensureDefaultLocale() {
	if (!globalConfig.localeError) config(en_default());
}
function _ensureDefaultMemoizer() {
	if (!globalConfig.memoizer) config({ memoizer: memoizer() });
}
var ZodType = /*@__PURE__*/ $constructor("ZodType", (inst, def) => {
	_ensureDefaultLocale();
	$ZodType.init(inst, def);
	inst.def = def;
	inst.type = def.type;
	return inst;
}, {
	check(...chks) {
		const def = this.def;
		return this.clone(mergeDefs(def, { checks: [...def.checks ?? [], ...chks.map((ch) => typeof ch === "function" ? { _zod: {
			check: ch,
			def: { check: "custom" },
			onattach: []
		} } : ch)] }), { parent: true });
	},
	with(...chks) {
		return this.check(...chks);
	},
	clone(def, params) {
		return clone(this, def, params);
	},
	brand() {
		return this;
	},
	register(reg, meta) {
		reg.add(this, meta);
		return this;
	},
	refine(check, params) {
		return this.check(refine(check, params));
	},
	superRefine(refinement, params) {
		return this.check(superRefine(refinement, params));
	},
	overwrite(fn) {
		return this.check(/* @__PURE__ */ _overwrite(fn));
	},
	optional() {
		return optional(this);
	},
	exactOptional() {
		return exactOptional(this);
	},
	nullable() {
		return nullable(this);
	},
	nullish() {
		return optional(nullable(this));
	},
	nonoptional(params) {
		return nonoptional(this, params);
	},
	array() {
		return array(this);
	},
	or(arg) {
		return union([this, arg]);
	},
	and(arg) {
		return intersection(this, arg);
	},
	transform(tx) {
		return pipe(this, transform(tx));
	},
	default(d) {
		return _default(this, d);
	},
	prefault(d) {
		return prefault(this, d);
	},
	catch(params) {
		return _catch(this, params);
	},
	pipe(target) {
		return pipe(this, target);
	},
	readonly() {
		return readonly(this);
	},
	describe(description) {
		const cl = this.clone();
		globalRegistry.add(cl, { description });
		return cl;
	},
	meta(...args) {
		if (args.length === 0) return globalRegistry.get(this);
		const cl = this.clone();
		globalRegistry.add(cl, args[0]);
		return cl;
	},
	isOptional() {
		return this.safeParse(void 0).success;
	},
	isNullable() {
		return this.safeParse(null).success;
	},
	apply(fn, ...args) {
		return args.length === 0 ? fn(this) : fn(this, ...args);
	},
	get "~standard"() {
		return hide(this, "~standard", {
			...standardProps(this),
			jsonSchema: {
				input: createStandardJSONSchemaMethod(this, "input"),
				output: createStandardJSONSchemaMethod(this, "output")
			}
		});
	},
	set "~standard"(value) {
		own(this, "~standard", value);
	},
	parse: function _parse(data, params) {
		return parse(this, data, params, { callee: _parse });
	},
	parseAsync: async function _parseAsync(data, params) {
		return await parseAsync(this, data, params, { callee: _parseAsync });
	},
	safeParse(data, params) {
		return safeParse(this, data, params);
	},
	async safeParseAsync(data, params) {
		return safeParseAsync(this, data, params);
	},
	get spa() {
		return this?.safeParseAsync;
	},
	set spa(value) {
		own(this, "spa", value);
	},
	validate(data, params) {
		return validate(this, data, params);
	},
	validateAsync(data, params) {
		return validateAsync$1(this, data, params);
	},
	encode: function _encode(data, params) {
		return encode(this, data, params, { callee: _encode });
	},
	decode: function _decode(data, params) {
		return decode(this, data, params, { callee: _decode });
	},
	encodeAsync: async function _encodeAsync(data, params) {
		return await encodeAsync(this, data, params, { callee: _encodeAsync });
	},
	decodeAsync: async function _decodeAsync(data, params) {
		return await decodeAsync(this, data, params, { callee: _decodeAsync });
	},
	safeEncode(data, params) {
		return safeEncode(this, data, params);
	},
	safeDecode(data, params) {
		return safeDecode(this, data, params);
	},
	async safeEncodeAsync(data, params) {
		return safeEncodeAsync(this, data, params);
	},
	async safeDecodeAsync(data, params) {
		return safeDecodeAsync(this, data, params);
	},
	toJSONSchema(params) {
		return createToJSONSchemaMethod(this, {})(params);
	},
	get description() {
		return globalRegistry.get(this)?.description;
	},
	get _def() {
		return this._zod.def;
	}
});
/** @internal */
var _ZodString = /*@__PURE__*/ $constructor("_ZodString", (inst, def) => {
	$ZodString.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => stringProcessor(inst, ctx, json, params);
}, /*@__PURE__*/ derived({
	format: (inst) => aggregateChecks(inst).format ?? null,
	minLength: (inst) => aggregateChecks(inst).minimum ?? null,
	maxLength: (inst) => aggregateChecks(inst).maximum ?? null
}, {
	regex(...args) {
		return this.check(/* @__PURE__ */ _regex(...args));
	},
	includes(...args) {
		return this.check(/* @__PURE__ */ _includes(...args));
	},
	startsWith(...args) {
		return this.check(/* @__PURE__ */ _startsWith(...args));
	},
	endsWith(...args) {
		return this.check(/* @__PURE__ */ _endsWith(...args));
	},
	min(...args) {
		return this.check(/* @__PURE__ */ _minLength(...args));
	},
	max(...args) {
		return this.check(/* @__PURE__ */ _maxLength(...args));
	},
	length(...args) {
		return this.check(/* @__PURE__ */ _length(...args));
	},
	nonempty(...args) {
		return this.check(/* @__PURE__ */ _minLength(1, ...args));
	},
	lowercase(params) {
		return this.check(/* @__PURE__ */ _lowercase(params));
	},
	uppercase(params) {
		return this.check(/* @__PURE__ */ _uppercase(params));
	},
	trim() {
		return this.check(/* @__PURE__ */ _trim());
	},
	normalize(...args) {
		return this.check(/* @__PURE__ */ _normalize(...args));
	},
	toLowerCase() {
		return this.check(/* @__PURE__ */ _toLowerCase());
	},
	toUpperCase() {
		return this.check(/* @__PURE__ */ _toUpperCase());
	},
	slugify() {
		return this.check(/* @__PURE__ */ _slugify());
	}
}));
var ZodString = /*@__PURE__*/ $constructor("ZodString", (inst, def) => {
	$ZodString.init(inst, def);
	_ZodString.init(inst, def);
}, {
	email(params) {
		return this.check(/* @__PURE__ */ _email(ZodEmail, params));
	},
	url(params) {
		return this.check(/* @__PURE__ */ _url(ZodURL, params));
	},
	jwt(params) {
		return this.check(/* @__PURE__ */ _jwt(ZodJWT, params));
	},
	emoji(params) {
		return this.check(/* @__PURE__ */ _emoji(ZodEmoji, params));
	},
	guid(params) {
		return this.check(/* @__PURE__ */ _guid(ZodGUID, params));
	},
	uuid(params) {
		return this.check(/* @__PURE__ */ _uuid(ZodUUID, params));
	},
	uuidv4(params) {
		return this.check(/* @__PURE__ */ _uuidv4(ZodUUID, params));
	},
	uuidv6(params) {
		return this.check(/* @__PURE__ */ _uuidv6(ZodUUID, params));
	},
	uuidv7(params) {
		return this.check(/* @__PURE__ */ _uuidv7(ZodUUID, params));
	},
	nanoid(params) {
		return this.check(/* @__PURE__ */ _nanoid(ZodNanoID, params));
	},
	cuid(params) {
		return this.check(/* @__PURE__ */ _cuid(ZodCUID, params));
	},
	cuid2(params) {
		return this.check(/* @__PURE__ */ _cuid2(ZodCUID2, params));
	},
	ulid(params) {
		return this.check(/* @__PURE__ */ _ulid(ZodULID, params));
	},
	base64(params) {
		return this.check(/* @__PURE__ */ _base64(ZodBase64, params));
	},
	base64url(params) {
		return this.check(/* @__PURE__ */ _base64url(ZodBase64URL, params));
	},
	xid(params) {
		return this.check(/* @__PURE__ */ _xid(ZodXID, params));
	},
	ksuid(params) {
		return this.check(/* @__PURE__ */ _ksuid(ZodKSUID, params));
	},
	ipv4(params) {
		return this.check(/* @__PURE__ */ _ipv4(ZodIPv4, params));
	},
	ipv6(params) {
		return this.check(/* @__PURE__ */ _ipv6(ZodIPv6, params));
	},
	cidrv4(params) {
		return this.check(/* @__PURE__ */ _cidrv4(ZodCIDRv4, params));
	},
	cidrv6(params) {
		return this.check(/* @__PURE__ */ _cidrv6(ZodCIDRv6, params));
	},
	e164(params) {
		return this.check(/* @__PURE__ */ _e164(ZodE164, params));
	},
	datetime(params) {
		return this.check(/* @__PURE__ */ _isoDateTime(ZodISODateTime, params));
	},
	date(params) {
		return this.check(/* @__PURE__ */ _isoDate(ZodISODate, params));
	},
	time(params) {
		return this.check(/* @__PURE__ */ _isoTime(ZodISOTime, params));
	},
	duration(params) {
		return this.check(/* @__PURE__ */ _isoDuration(ZodISODuration, params));
	}
});
function string(params) {
	return /* @__PURE__ */ _string(ZodString, params);
}
var ZodStringFormat = /*@__PURE__*/ $constructor("ZodStringFormat", (inst, def) => {
	$ZodStringFormat.init(inst, def);
	_ZodString.init(inst, def);
});
var ZodISODateTime = /*@__PURE__*/ $constructor("ZodISODateTime", (inst, def) => {
	$ZodISODateTime.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodISODate = /*@__PURE__*/ $constructor("ZodISODate", (inst, def) => {
	$ZodISODate.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodISOTime = /*@__PURE__*/ $constructor("ZodISOTime", (inst, def) => {
	$ZodISOTime.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodISODuration = /*@__PURE__*/ $constructor("ZodISODuration", (inst, def) => {
	$ZodISODuration.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodEmail = /*@__PURE__*/ $constructor("ZodEmail", (inst, def) => {
	$ZodEmail.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodGUID = /*@__PURE__*/ $constructor("ZodGUID", (inst, def) => {
	$ZodGUID.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodUUID = /*@__PURE__*/ $constructor("ZodUUID", (inst, def) => {
	$ZodUUID.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodURL = /*@__PURE__*/ $constructor("ZodURL", (inst, def) => {
	$ZodURL.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodEmoji = /*@__PURE__*/ $constructor("ZodEmoji", (inst, def) => {
	$ZodEmoji.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodNanoID = /*@__PURE__*/ $constructor("ZodNanoID", (inst, def) => {
	$ZodNanoID.init(inst, def);
	ZodStringFormat.init(inst, def);
});
/**
* @deprecated CUID v1 is deprecated by its authors due to information leakage
* (timestamps embedded in the id). Use {@link ZodCUID2} instead.
* See https://github.com/paralleldrive/cuid.
*/
var ZodCUID = /*@__PURE__*/ $constructor("ZodCUID", (inst, def) => {
	$ZodCUID.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodCUID2 = /*@__PURE__*/ $constructor("ZodCUID2", (inst, def) => {
	$ZodCUID2.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodULID = /*@__PURE__*/ $constructor("ZodULID", (inst, def) => {
	$ZodULID.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodXID = /*@__PURE__*/ $constructor("ZodXID", (inst, def) => {
	$ZodXID.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodKSUID = /*@__PURE__*/ $constructor("ZodKSUID", (inst, def) => {
	$ZodKSUID.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodIPv4 = /*@__PURE__*/ $constructor("ZodIPv4", (inst, def) => {
	$ZodIPv4.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodIPv6 = /*@__PURE__*/ $constructor("ZodIPv6", (inst, def) => {
	$ZodIPv6.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodCIDRv4 = /*@__PURE__*/ $constructor("ZodCIDRv4", (inst, def) => {
	$ZodCIDRv4.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodCIDRv6 = /*@__PURE__*/ $constructor("ZodCIDRv6", (inst, def) => {
	$ZodCIDRv6.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodBase64 = /*@__PURE__*/ $constructor("ZodBase64", (inst, def) => {
	$ZodBase64.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodBase64URL = /*@__PURE__*/ $constructor("ZodBase64URL", (inst, def) => {
	$ZodBase64URL.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodE164 = /*@__PURE__*/ $constructor("ZodE164", (inst, def) => {
	$ZodE164.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodJWT = /*@__PURE__*/ $constructor("ZodJWT", (inst, def) => {
	$ZodJWT.init(inst, def);
	ZodStringFormat.init(inst, def);
});
var ZodNumber = /*@__PURE__*/ $constructor("ZodNumber", (inst, def) => {
	$ZodNumber.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => numberProcessor(inst, ctx, json, params);
	inst.isFinite = true;
}, /*@__PURE__*/ derived({
	minValue: (inst) => {
		const { minimum, exclusiveMinimum } = aggregateChecks(inst);
		return Math.max(minimum ?? Number.NEGATIVE_INFINITY, exclusiveMinimum ?? Number.NEGATIVE_INFINITY);
	},
	maxValue: (inst) => {
		const { maximum, exclusiveMaximum } = aggregateChecks(inst);
		return Math.min(maximum ?? Number.POSITIVE_INFINITY, exclusiveMaximum ?? Number.POSITIVE_INFINITY);
	},
	isInt: (inst) => {
		const { isInt, multipleOf } = aggregateChecks(inst);
		return !!isInt || !!multipleOf?.some(Number.isSafeInteger);
	},
	format: (inst) => aggregateChecks(inst).format ?? null
}, {
	gt(value, params) {
		return this.check(/* @__PURE__ */ _gt(value, params));
	},
	gte(value, params) {
		return this.check(/* @__PURE__ */ _gte(value, params));
	},
	min(value, params) {
		return this.check(/* @__PURE__ */ _gte(value, params));
	},
	lt(value, params) {
		return this.check(/* @__PURE__ */ _lt(value, params));
	},
	lte(value, params) {
		return this.check(/* @__PURE__ */ _lte(value, params));
	},
	max(value, params) {
		return this.check(/* @__PURE__ */ _lte(value, params));
	},
	int(params) {
		return this.check(int(params));
	},
	safe(params) {
		return this.check(int(params));
	},
	positive(params) {
		return this.check(/* @__PURE__ */ _gt(0, params));
	},
	nonnegative(params) {
		return this.check(/* @__PURE__ */ _gte(0, params));
	},
	negative(params) {
		return this.check(/* @__PURE__ */ _lt(0, params));
	},
	nonpositive(params) {
		return this.check(/* @__PURE__ */ _lte(0, params));
	},
	multipleOf(value, params) {
		return this.check(/* @__PURE__ */ _multipleOf(value, params));
	},
	step(value, params) {
		return this.check(/* @__PURE__ */ _multipleOf(value, params));
	},
	finite() {
		return this;
	}
}));
function number(params) {
	return /* @__PURE__ */ _number(ZodNumber, params);
}
var ZodNumberFormat = /*@__PURE__*/ $constructor("ZodNumberFormat", (inst, def) => {
	$ZodNumberFormat.init(inst, def);
	ZodNumber.init(inst, def);
});
function int(params) {
	return /* @__PURE__ */ _int(ZodNumberFormat, params);
}
var ZodBoolean = /*@__PURE__*/ $constructor("ZodBoolean", (inst, def) => {
	$ZodBoolean.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => booleanProcessor(inst, ctx, json, params);
});
function boolean(params) {
	return /* @__PURE__ */ _boolean(ZodBoolean, params);
}
var ZodUnknown = /*@__PURE__*/ $constructor("ZodUnknown", (inst, def) => {
	$ZodUnknown.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => void 0;
});
function unknown() {
	return /* @__PURE__ */ _unknown(ZodUnknown);
}
var ZodNever = /*@__PURE__*/ $constructor("ZodNever", (inst, def) => {
	$ZodNever.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => neverProcessor(inst, ctx, json, params);
});
function never(params) {
	return /* @__PURE__ */ _never(ZodNever, params);
}
var ZodArray = /*@__PURE__*/ $constructor("ZodArray", (inst, def) => {
	_ensureDefaultMemoizer();
	$ZodArray.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => arrayProcessor(inst, ctx, json, params);
	inst.element = def.element;
}, {
	min(n, params) {
		return this.check(/* @__PURE__ */ _minLength(n, params));
	},
	nonempty(params) {
		return this.check(/* @__PURE__ */ _minLength(1, params));
	},
	max(n, params) {
		return this.check(/* @__PURE__ */ _maxLength(n, params));
	},
	length(n, params) {
		return this.check(/* @__PURE__ */ _length(n, params));
	},
	unwrap() {
		return this.element;
	}
});
function array(element, params) {
	return /* @__PURE__ */ _array(ZodArray, element, params);
}
var ZodObject = /*@__PURE__*/ $constructor("ZodObject", (inst, def) => {
	_ensureDefaultMemoizer();
	$ZodObjectJIT.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => objectProcessor(inst, ctx, json, params);
	installLazyProp(inst, "shape", (self) => self._zod.def.shape, false);
}, {
	keyof() {
		return _enum(Object.keys(this._zod.def.shape));
	},
	catchall(catchall) {
		return this.clone(mergeDefs(this._zod.def, { catchall }));
	},
	passthrough() {
		return this.clone(mergeDefs(this._zod.def, { catchall: unknown() }));
	},
	loose() {
		return this.clone(mergeDefs(this._zod.def, { catchall: unknown() }));
	},
	strict() {
		return this.clone(mergeDefs(this._zod.def, { catchall: never() }));
	},
	strip() {
		return this.clone(mergeDefs(this._zod.def, { catchall: void 0 }));
	},
	extend(incoming) {
		return extend(this, incoming);
	},
	safeExtend(incoming) {
		return safeExtend(this, incoming);
	},
	merge(other) {
		return merge(this, other);
	},
	pick(mask) {
		return pick(this, mask);
	},
	omit(mask) {
		return omit(this, mask);
	},
	partial(...args) {
		return partial(ZodOptional, this, args[0]);
	},
	exactPartial(...args) {
		return partial(ZodExactOptional, this, args[0], "exactPartial");
	},
	required(...args) {
		return required(ZodNonOptional, this, args[0]);
	}
});
function object(shape, params) {
	return new ZodObject({
		type: "object",
		shape: shape ?? {},
		...normalizeParams(params)
	});
}
var ZodUnion = /*@__PURE__*/ $constructor("ZodUnion", (inst, def) => {
	$ZodUnion.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => unionProcessor(inst, ctx, json, params);
	inst.options = def.options;
});
function union(options, params) {
	return new ZodUnion({
		type: "union",
		options,
		...normalizeParams(params)
	});
}
var ZodIntersection = /*@__PURE__*/ $constructor("ZodIntersection", (inst, def) => {
	$ZodIntersection.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => intersectionProcessor(inst, ctx, json, params);
});
function intersection(left, right) {
	return new ZodIntersection({
		type: "intersection",
		left,
		right
	});
}
var ZodTuple = /*@__PURE__*/ $constructor("ZodTuple", (inst, def) => {
	_ensureDefaultMemoizer();
	$ZodTuple.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => tupleProcessor(inst, ctx, json, params);
}, {
	rest(rest) {
		return this.clone({
			...this._zod.def,
			rest
		});
	},
	partial() {
		const def = this._zod.def;
		if (def.checks?.length) throw new Error(".partial() cannot be used on tuple schemas containing refinements");
		return this.clone({
			...def,
			items: def.items.map((item) => new ZodOptional({
				type: "optional",
				innerType: item
			}))
		});
	}
});
function tuple(items, _paramsOrRest, _params) {
	const hasRest = _paramsOrRest instanceof $ZodType;
	return new ZodTuple({
		type: "tuple",
		items,
		rest: hasRest ? _paramsOrRest : null,
		...normalizeParams(hasRest ? _params : _paramsOrRest)
	});
}
var ZodEnum = /*@__PURE__*/ $constructor("ZodEnum", (inst, def) => {
	$ZodEnum.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => enumProcessor(inst, ctx, json, params);
	inst.enum = def.entries;
	inst.options = [...inst._zod.values];
	const keys = new Set(Object.keys(def.entries));
	inst.extract = (values, params) => {
		const newEntries = {};
		for (const value of values) if (keys.has(value)) newEntries[value] = def.entries[value];
		else throw new Error(`Key ${value} not found in enum`);
		return new ZodEnum({
			...def,
			checks: [],
			...normalizeParams(params),
			entries: newEntries
		});
	};
	inst.exclude = (values, params) => {
		const newEntries = { ...def.entries };
		for (const value of values) if (keys.has(value)) delete newEntries[value];
		else throw new Error(`Key ${value} not found in enum`);
		return new ZodEnum({
			...def,
			checks: [],
			...normalizeParams(params),
			entries: newEntries
		});
	};
});
function _enum(values, params) {
	return new ZodEnum({
		type: "enum",
		entries: Array.isArray(values) ? Object.fromEntries(values.map((v) => [v, v])) : values,
		...normalizeParams(params)
	});
}
var ZodLiteral = /*@__PURE__*/ $constructor("ZodLiteral", (inst, def) => {
	$ZodLiteral.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => literalProcessor(inst, ctx, json, params);
	inst.values = new Set(def.values);
	Object.defineProperty(inst, "value", { get() {
		if (def.values.length > 1) throw new Error("This schema contains multiple valid literal values. Use `.values` instead.");
		return def.values[0];
	} });
});
function literal(value, params) {
	return new ZodLiteral({
		type: "literal",
		values: Array.isArray(value) ? value : [value],
		...normalizeParams(params)
	});
}
var ZodTransform = /*@__PURE__*/ $constructor("ZodTransform", (inst, def) => {
	_ensureDefaultMemoizer();
	$ZodTransform.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => transformProcessor(inst, ctx, json, params);
	inst._zod.parse = (payload, _ctx) => {
		if (_ctx.direction === "backward") throw new $ZodEncodeError(inst.constructor.name);
		payload.addIssue = (issue$1) => {
			if (typeof issue$1 === "string") payload.issues.push(issue(issue$1, payload.value, def));
			else {
				const _issue = issue$1;
				if (_issue.fatal) _issue.continue = false;
				_issue.code ?? (_issue.code = "custom");
				if (!("input" in _issue)) _issue.input = payload.value;
				_issue.inst ?? (_issue.inst = inst);
				payload.issues.push(issue(_issue));
			}
		};
		const output = def.transform(payload.value, payload);
		if (output instanceof Promise) return output.then((output) => {
			payload.value = output;
			return payload;
		});
		payload.value = output;
		return payload;
	};
});
function transform(fn) {
	return new ZodTransform({
		type: "transform",
		transform: fn
	});
}
var ZodOptional = /*@__PURE__*/ $constructor("ZodOptional", (inst, def) => {
	$ZodOptional.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => optionalProcessor(inst, ctx, json, params);
	inst.unwrap = () => inst._zod.def.innerType;
});
function optional(innerType) {
	return new ZodOptional({
		type: "optional",
		innerType
	});
}
var ZodExactOptional = /*@__PURE__*/ $constructor("ZodExactOptional", (inst, def) => {
	$ZodExactOptional.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => optionalProcessor(inst, ctx, json, params);
	inst.unwrap = () => inst._zod.def.innerType;
});
function exactOptional(innerType) {
	return new ZodExactOptional({
		type: "optional",
		innerType
	});
}
var ZodNullable = /*@__PURE__*/ $constructor("ZodNullable", (inst, def) => {
	$ZodNullable.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => nullableProcessor(inst, ctx, json, params);
	inst.unwrap = () => inst._zod.def.innerType;
});
function nullable(innerType) {
	return new ZodNullable({
		type: "nullable",
		innerType
	});
}
var ZodDefault = /*@__PURE__*/ $constructor("ZodDefault", (inst, def) => {
	$ZodDefault.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => defaultProcessor(inst, ctx, json, params);
	inst.unwrap = () => inst._zod.def.innerType;
	inst.removeDefault = inst.unwrap;
});
function _default(innerType, defaultValue) {
	return new ZodDefault({
		type: "default",
		innerType,
		get defaultValue() {
			return typeof defaultValue === "function" ? defaultValue() : shallowClone(defaultValue);
		}
	});
}
var ZodPrefault = /*@__PURE__*/ $constructor("ZodPrefault", (inst, def) => {
	$ZodPrefault.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => prefaultProcessor(inst, ctx, json, params);
	inst.unwrap = () => inst._zod.def.innerType;
});
function prefault(innerType, defaultValue) {
	return new ZodPrefault({
		type: "prefault",
		innerType,
		get defaultValue() {
			return typeof defaultValue === "function" ? defaultValue() : shallowClone(defaultValue);
		}
	});
}
var ZodNonOptional = /*@__PURE__*/ $constructor("ZodNonOptional", (inst, def) => {
	$ZodNonOptional.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => nonoptionalProcessor(inst, ctx, json, params);
	inst.unwrap = () => inst._zod.def.innerType;
});
function nonoptional(innerType, params) {
	return new ZodNonOptional({
		type: "nonoptional",
		innerType,
		...normalizeParams(params)
	});
}
var ZodCatch = /*@__PURE__*/ $constructor("ZodCatch", (inst, def) => {
	$ZodCatch.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => catchProcessor(inst, ctx, json, params);
	inst.unwrap = () => inst._zod.def.innerType;
	inst.removeCatch = inst.unwrap;
});
function _catch(innerType, catchValue) {
	return new ZodCatch({
		type: "catch",
		innerType,
		catchValue: typeof catchValue === "function" ? catchValue : constantCatch(catchValue)
	});
}
var ZodPipe = /*@__PURE__*/ $constructor("ZodPipe", (inst, def) => {
	$ZodPipe.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => pipeProcessor(inst, ctx, json, params);
	inst.in = def.in;
	inst.out = def.out;
});
function pipe(in_, out) {
	return new ZodPipe({
		type: "pipe",
		in: in_,
		out
	});
}
var ZodReadonly = /*@__PURE__*/ $constructor("ZodReadonly", (inst, def) => {
	$ZodReadonly.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => readonlyProcessor(inst, ctx, json, params);
	inst.unwrap = () => inst._zod.def.innerType;
});
function readonly(innerType) {
	return new ZodReadonly({
		type: "readonly",
		innerType
	});
}
var ZodCustom = /*@__PURE__*/ $constructor("ZodCustom", (inst, def) => {
	$ZodCustom.init(inst, def);
	ZodType.init(inst, def);
	inst._zod.processJSONSchema = (ctx, json, params) => customProcessor(inst, ctx, json, params);
});
function refine(fn, _params = {}) {
	return /* @__PURE__ */ _refine(ZodCustom, fn, _params);
}
function superRefine(fn, params) {
	return /* @__PURE__ */ _superRefine(fn, params);
}
// src/api/schemas.ts
/**
* Runtime schemas for every response type in ../types/board.ts.
*
* The HTTP client validates each server payload against these schemas
* before it reaches the UI, so malformed JSON fails fast with an
* `ApiError` naming the offending field instead of poisoning the game
* state with `undefined`s.
*
* Field names and optionality mirror the Rust structs in
* `src/server/types.rs`: `Option<T>` serialised without
* `skip_serializing_if` → `.nullable()`, with `skip_serializing_if`
* → `.optional()`.
*/
/**
* Tie a schema to its hand-written interface in types/board.ts.
*
* Zod's `.optional()` infers `prop?: T | undefined`, which is not
* assignable to the interface's `prop?: T` under
* `exactOptionalPropertyTypes` even though both read identically. This
* cast is compile-time only (validation behaviour is untouched) and
* records the schema ↔ interface pairing in one place.
*/
function checked(schema) {
	return schema;
}
/** 0 = Black, 1 = White. */
var pieceColor = union([literal(0), literal(1)]);
/** `[row, col]`. */
var square = tuple([number(), number()]);
var boardStateSchema = checked(object({
	board: array(array(checked(object({
		piece: string(),
		color: pieceColor,
		name: string(),
		value: number(),
		is_royal: boolean()
	})).nullable())),
	side_to_move: pieceColor,
	move_number: number(),
	black_pieces: number(),
	white_pieces: number(),
	game_result: string().nullable(),
	version: number(),
	tsfen: string(),
	eval_score: number(),
	material_score: number(),
	no_progress_plies: number(),
	mode: string(),
	move_log: array(string()),
	score_history: array(number()),
	game_over: boolean(),
	repetition_count: number(),
	repetition_limit: number(),
	repetition_reached: boolean()
}));
var moveDataSchema = checked(object({
	from: square.nullable().optional(),
	to: square,
	promotion: boolean(),
	is_igui: boolean(),
	captured: string().nullable(),
	mid_sq: number().nullable().optional()
}));
/** `GET /api/moves?r=&c=` response. */
var moveListSchema = checked(object({
	moves: array(moveDataSchema),
	from: square
}));
var legalMovesSchema = checked(object({
	moves: array(moveDataSchema),
	count: number(),
	side_to_move: pieceColor,
	game_over: boolean()
}));
var lastMoveSchema = checked(object({
	from: square,
	to: square
}));
var searchStatsSchema = checked(object({
	depth: number(),
	score: number(),
	nodes: number(),
	time_ms: number(),
	hashfull: number()
}));
var moveResponseSchema = checked(object({
	ok: boolean(),
	error: string().nullable().optional(),
	board: boardStateSchema.nullable().optional(),
	last_move: lastMoveSchema.nullable().optional(),
	search: searchStatsSchema.nullable().optional()
}));
var undoResponseSchema = checked(object({
	ok: boolean(),
	error: string().nullable().optional(),
	board: boardStateSchema.nullable().optional(),
	undone_plies: number()
}));
var newGameSchema = checked(object({
	ok: boolean(),
	version: number()
}));
var searchResponseSchema = checked(object({
	ok: boolean(),
	best_move: moveDataSchema.nullable().optional(),
	score: number(),
	nodes: number(),
	time_ms: number(),
	hashfull: number(),
	depth: number(),
	pv: array(moveDataSchema),
	root_moves: array(object({
		mv: moveDataSchema,
		score: number()
	})),
	tsfen: string()
}));
var navigateSchema = checked(object({
	ok: boolean(),
	error: string().nullable().optional(),
	board: boardStateSchema.nullable().optional(),
	ply: number(),
	timeline_len: number()
}));
var positionInfoSchema = checked(object({
	tsfen: string(),
	side_to_move: pieceColor,
	move_number: number()
}));
var saveInfoSchema = checked(object({
	ok: boolean(),
	tsfen: string(),
	move_log: array(string()),
	version: number()
}));
var pieceInfoSchema = checked(object({
	abbrev: string(),
	name: string(),
	value: number(),
	promotes_to: string().nullable(),
	slide_directions: number(),
	jump_destinations: number(),
	has_hook: boolean(),
	area_steps: number(),
	has_range_capture: boolean(),
	has_igui: boolean(),
	is_royal: boolean(),
	betza: string().nullable(),
	slides: array(tuple([number(), number()])),
	jumps: array(tuple([number(), number()])),
	hook: _enum(["orthogonal", "diagonal"]).nullable(),
	area: number(),
	range_capture: array(number())
}));
var pieceListSchema = checked(object({
	count: number(),
	pieces: array(pieceInfoSchema)
}));
var engineInfoSchema = checked(object({
	name: string(),
	version: string(),
	board_size: number(),
	num_squares: number(),
	piece_types: number(),
	royal_piece_types: number(),
	black_pieces: number(),
	white_pieces: number(),
	side_to_move: pieceColor,
	move_number: number(),
	eval_backend: string(),
	using_nnue: boolean(),
	hash_mb: number(),
	default_threads: number(),
	max_threads: number(),
	search_techniques: array(string())
}));
var evalInfoSchema = checked(object({
	eval_score: number(),
	material_score: number(),
	black_pieces: number(),
	white_pieces: number(),
	side_to_move: pieceColor
}));
var perftInfoSchema = checked(object({
	ok: boolean(),
	depth: number(),
	nodes: number(),
	time_ms: number(),
	tsfen: string()
}));
var statusInfoSchema = checked(object({
	game_over: boolean(),
	result: string().nullable(),
	half_move: number(),
	move_number: number(),
	black_pieces: number(),
	white_pieces: number(),
	move_log: array(string()),
	tsfen: string(),
	version: number(),
	repetition_count: number(),
	repetition_limit: number(),
	repetition_reached: boolean()
}));
var repetitionInfoSchema = checked(object({
	repetition_count: number(),
	repetition_limit: number(),
	repetition_reached: boolean(),
	tsfen: string(),
	side_to_move: pieceColor
}));
var historyInfoSchema = checked(object({
	move_log: array(string()),
	half_move: number(),
	game_over: boolean(),
	score_history: array(number())
}));
var healthInfoSchema = checked(object({
	ok: boolean(),
	name: string(),
	version: string(),
	board_size: number(),
	piece_types: number()
}));
/** One structured server log entry (`GET /api/logs`). */
var logEntrySchema = object({
	ts_ms: number(),
	level: _enum([
		"error",
		"warn",
		"info",
		"debug"
	]),
	request_id: string(),
	target: string(),
	message: string()
});
var logsResponseSchema = object({
	total: number(),
	returned: number(),
	entries: array(logEntrySchema)
});
/** Public runtime limits (`GET /api/config`). */
var configSchema = object({
	version: string(),
	board_size: number(),
	max_body_bytes: number(),
	max_concurrent_searches: number(),
	max_sessions: number(),
	sessions: boolean(),
	anon_policy: _enum([
		"auto",
		"error",
		"shared"
	]),
	log_capacity: number(),
	log_file_enabled: boolean()
});
/** GPU/graphics adapters detected by the server's wgpu backend. */
var gpuAdapterSchema = object({
	backend: string(),
	name: string(),
	vendor_device: tuple([number(), number()]).nullable(),
	driver: string().nullable(),
	compute: boolean()
});
var gpuResponseSchema = object({
	detect_enabled: boolean(),
	adapters: array(gpuAdapterSchema),
	report: string()
});
// src/api/client.ts
var BASE = "";
/**
* Hard timeout for every API request. The server clamps search time to
* `MAX_TIME_MS`, but a hung process or a proxy that drops the response would
* otherwise leave `fetch` pending forever. `AbortController` gives the UI a
* deterministic failure instead. Exported so tests can assert the behaviour.
*/
var REQUEST_TIMEOUT_MS = 6e4;
var ApiError = class extends Error {
	status;
	constructor(message, status) {
		super(message);
		this.name = "ApiError";
		this.status = status;
	}
};
/**
* Per-tab session id sent as `X-Session-Id`. Shared-mode servers ignore it;
* a server started with `--sessions`/`TAIKYOKU_SESSIONS=1` uses it to give
* every visitor (browser tab) an isolated game. See docs/WEB.md.
*
* `sessionStorage` is deliberately used (not localStorage): two tabs of the
* same browser are two separate games. Ids are restricted to
* [A-Za-z0-9_-], the charset the server accepts.
*/
function sessionId() {
	const store = typeof sessionStorage !== "undefined" ? sessionStorage : null;
	if (!store) return "anonymous";
	let id = store.getItem("taikyoku_session");
	if (!id) {
		id = globalThis.crypto?.randomUUID?.() ?? `t-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
		store.setItem("taikyoku_session", id);
	}
	return id;
}
async function request(path, schema, init) {
	const controller = new AbortController();
	const timer = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);
	try {
		const res = await fetch(`${BASE}${path}`, {
			headers: {
				Accept: "application/json",
				"X-Session-Id": sessionId(),
				...init?.body ? { "Content-Type": "application/json" } : {}
			},
			...init,
			signal: controller.signal
		});
		let payload = null;
		const text = await res.text();
		if (text) try {
			payload = JSON.parse(text);
		} catch {
			payload = null;
		}
		if (!res.ok) throw new ApiError(payload?.error ?? `HTTP ${res.status} ${res.statusText} (${path})`, res.status);
		const parsed = schema.safeParse(payload);
		if (!parsed.success) {
			const issue = parsed.error.issues[0];
			const where = issue && issue.path.length > 0 ? ` at "${issue.path.join(".")}"` : "";
			const more = parsed.error.issues.length > 1 ? ` (+${parsed.error.issues.length - 1} more)` : "";
			throw new ApiError(`Invalid response from ${path}: ${issue?.message ?? "validation failed"}${where}${more}`, res.status);
		}
		return parsed.data;
	} catch (err) {
		if (controller.signal.aborted && err instanceof DOMException && err.name === "AbortError") throw new ApiError(`Request to ${path} timed out after ${REQUEST_TIMEOUT_MS} ms`, 408);
		throw err;
	} finally {
		clearTimeout(timer);
	}
}
var activeBackend = null;
/** Switch the whole UI to another backend (e.g. the in-browser WASM engine). */
function setApiBackend(backend) {
	activeBackend = backend;
}
var get = (path, schema) => request(path, schema);
var post = (path, schema, body) => request(path, schema, body === void 0 ? { method: "POST" } : {
	method: "POST",
	body: JSON.stringify(body)
});
/** Fetch the full board state. */
function fetchState() {
	if (activeBackend) return activeBackend.fetchState();
	return get("/api/state", boardStateSchema);
}
/** Move log + score history. */
function fetchHistory() {
	if (activeBackend) return activeBackend.fetchHistory();
	return get("/api/history", historyInfoSchema);
}
/** Legal moves for the piece on `(r, c)`. */
function fetchMoves(r, c) {
	if (activeBackend) return activeBackend.fetchMoves(r, c);
	return get(`/api/moves?r=${r}&c=${c}`, moveListSchema);
}
/** Every legal move of the side to move. */
function fetchLegalMoves() {
	if (activeBackend) return activeBackend.fetchLegalMoves();
	return get("/api/legal-moves", legalMovesSchema);
}
/** Start a new game. */
function newGame() {
	if (activeBackend) return activeBackend.newGame();
	return post("/api/new-game", newGameSchema);
}
/** Apply a human move. */
function sendMove(from, to, promotion = false, mid_sq) {
	if (activeBackend) return activeBackend.sendMove(from, to, promotion, mid_sq);
	return post("/api/move", moveResponseSchema, {
		from,
		to,
		promotion,
		mid_sq: mid_sq ?? null
	});
}
/** Ask the AI to search and apply a move. `depth = 0` means random. */
function sendAiMove(depth = 3, timeLimit = 3e4) {
	if (activeBackend) return activeBackend.sendAiMove(depth, timeLimit);
	return post("/api/ai-move", moveResponseSchema, {
		depth,
		time_limit: timeLimit
	});
}
/** Analysis search — does not mutate the board. */
function analyze(depth = 2, timeLimit = 1e4) {
	if (activeBackend) return activeBackend.analyze(depth, timeLimit);
	return post("/api/search", searchResponseSchema, {
		depth,
		time_limit: timeLimit
	});
}
/** Undo the last `plies` moves (default 1). */
function undo(plies = 1) {
	if (activeBackend) return activeBackend.undo(plies);
	return post("/api/undo", undoResponseSchema, { plies });
}
/** Redo previously undone plies during review. */
function forward(plies = 1) {
	if (activeBackend) return activeBackend.forward(plies);
	return post("/api/forward", navigateSchema, { plies });
}
/** Jump to an absolute ply from the start of the game. */
function gotoPly(ply) {
	if (activeBackend) return activeBackend.gotoPly(ply);
	return post("/api/goto", navigateSchema, { ply });
}
function saveGame() {
	if (activeBackend) return activeBackend.saveGame();
	return get("/api/save", saveInfoSchema);
}
function loadGame(tsfen) {
	if (activeBackend) return activeBackend.loadGame(tsfen);
	return post("/api/load", boardStateSchema, { tsfen });
}
/** Piece database entry by abbreviation; throws `ApiError` 404 when unknown. */
function pieceInfo(abbrev) {
	if (activeBackend) return activeBackend.pieceInfo(abbrev);
	return get(`/api/piece-info/${encodeURIComponent(abbrev)}`, pieceInfoSchema);
}
/** Engine metadata: sizes, backend, hash size, search techniques. */
function fetchEngineInfo() {
	if (activeBackend) return activeBackend.fetchEngineInfo();
	return get("/api/engine-info", engineInfoSchema);
}
/** Static evaluation and material balance. */
function fetchEval() {
	if (activeBackend) return activeBackend.fetchEval();
	return get("/api/evaluate", evalInfoSchema);
}
/** Legal-move node count to a bounded depth (perft verification). */
function fetchPerft(depth = 2) {
	if (activeBackend) return activeBackend.fetchPerft(depth);
	return get(`/api/perft?depth=${depth}`, perftInfoSchema);
}
/** Public runtime limits, so the UI never hard-codes them. */
function fetchConfig() {
	if (activeBackend) return activeBackend.fetchConfig();
	return get("/api/config", configSchema);
}
/** GPU/graphics adapters visible to the server (Vulkan/Metal/DX12/GL). */
function fetchGpu() {
	if (activeBackend) return activeBackend.fetchGpu();
	return get("/api/gpu", gpuResponseSchema);
}
/** Most recent structured log entries (newest last). */
function fetchLogs(limit = 50) {
	if (activeBackend) return activeBackend.fetchLogs(limit);
	return get(`/api/logs?limit=${limit}`, logsResponseSchema);
}
// src/game/export.ts
/** Marker that identifies a file written by the web GUI. */
var GAME_FILE_FORMAT = "taikyokushogi-game";
/** Build the JSON-serialisable game record from a board snapshot. */
function buildGameFile(board, options = {}) {
	const exportedAt = options.exportedAt ?? /* @__PURE__ */ new Date();
	const engine = options.engine;
	return {
		format: GAME_FILE_FORMAT,
		version: 1,
		exported_at: exportedAt.toISOString(),
		app: "taikyokushogi-web",
		engine: engine ? {
			name: engine.name,
			version: engine.version
		} : null,
		tsfen: board.tsfen,
		moves: [...board.move_log],
		side: board.side_to_move === 0 ? "b" : "w",
		move_number: board.move_number,
		result: board.game_result,
		black_pieces: board.black_pieces,
		white_pieces: board.white_pieces,
		no_progress_plies: board.no_progress_plies
	};
}
/** Pretty-print a game record with a trailing newline (text-file friendly). */
function serializeGameFile(file) {
	return `${JSON.stringify(file, null, 2)}\n`;
}
/** Matches the move-log lines produced by `record_move` in the Rust server. */
var MOVE_LOG_RE = /^(\d+)\.\s+(Black|White):\s+(\S+)\s+\((\d+),(\d+)\)-\((\d+),(\d+)\)(\+)?$/;
function parseMoveLogEntry(entry) {
	const match = MOVE_LOG_RE.exec(entry.trim());
	if (!match) return null;
	const [, , side, piece, fromRow, fromCol, toRow, toCol, promotion] = match;
	if (!side || !piece || !fromRow || !fromCol || !toRow || !toCol) return null;
	return {
		side: side === "Black" ? "b" : "w",
		piece,
		from: [Number(fromRow), Number(fromCol)],
		to: [Number(toRow), Number(toCol)],
		promotion: promotion === "+"
	};
}
/** Columns 0–25 are files a–z; 26–35 are A–J (same as the CLI). */
function squareName([row, col]) {
	return `${col < 26 ? String.fromCharCode(97 + col) : String.fromCharCode(65 + col - 26)}${row + 1}`;
}
/**
* Full-move number for every ply. The engine increments `move_number` after
* White's move, so the last ply's number can be derived from the current
* snapshot and then walked back to the first logged ply.
*/
function pgnMoveNumbers(moves, board) {
	if (moves.length === 0) return [];
	let full = board.move_number - (board.side_to_move === 0 ? 1 : 0);
	for (const move of moves.slice(0, -1)) if (move.side === "w") full -= 1;
	full = Math.max(1, full);
	const numbers = [];
	for (const move of moves) {
		numbers.push(full);
		if (move.side === "w") full += 1;
	}
	return numbers;
}
function pgnMoveToken(move) {
	const suffix = move.promotion ? "+" : "";
	return `${move.piece}.${squareName(move.from)}-${squareName(move.to)}${suffix}`;
}
function wrapWords(text, width = 80) {
	const words = text.split(/\s+/).filter(Boolean);
	const lines = [];
	let line = "";
	for (const word of words) if (line.length === 0) line = word;
	else if (line.length + 1 + word.length <= width) line += ` ${word}`;
	else {
		lines.push(line);
		line = word;
	}
	if (line.length > 0) lines.push(line);
	return lines.join("\n");
}
function pgnResult(result) {
	switch (result) {
		case "black_wins": return "1-0";
		case "white_wins": return "0-1";
		case "draw": return "1/2-1/2";
		default: return "*";
	}
}
function pgnDate(when) {
	const pad = (value) => String(value).padStart(2, "0");
	return `${when.getFullYear()}.${pad(when.getMonth() + 1)}.${pad(when.getDate())}`;
}
function pgnTag(name, value) {
	return `[${name} "${value.replace(/\\/g, "\\\\").replace(/"/g, "\\\"")}"]`;
}
/** Build a PGN-style record. See the module comment for the format caveat. */
function buildPgn(board, options = {}) {
	const exportedAt = options.exportedAt ?? /* @__PURE__ */ new Date();
	const engine = options.engine;
	const moves = board.move_log.map(parseMoveLogEntry).filter((move) => move !== null);
	const result = pgnResult(board.game_result);
	const tags = [
		["Event", "Taikyoku Shogi - Web Game"],
		["Site", "Taikyoku Shogi Web GUI"],
		["Date", pgnDate(exportedAt)],
		["Round", "-"],
		["White", "?"],
		["Black", "?"],
		["Result", result],
		["Variant", "Taikyoku Shogi"],
		["BoardSize", "36x36"],
		["MoveFormat", "piece.from-to"],
		["Mode", board.mode],
		["PlyCount", String(moves.length)]
	];
	if (engine) tags.push(["Engine", `${engine.name} ${engine.version}`]);
	if (board.game_result) tags.push(["Termination", board.game_result.replace(/_/g, " ")]);
	const numbers = pgnMoveNumbers(moves, board);
	const parts = [];
	moves.forEach((move, index) => {
		const token = pgnMoveToken(move);
		if (move.side === "b" || index === 0) parts.push(`${numbers[index]}${move.side === "b" ? "." : "..."}`);
		parts.push(token);
	});
	parts.push(result);
	return `${tags.map(([name, value]) => pgnTag(name, value)).join("\n")}\n\n${wrapWords(parts.join(" "))}\n`;
}
/** Timestamped download name, e.g. `taikyoku-game-20261110-153012-move-42.json`. */
function gameFileName(when, moveNumber, format = "json") {
	const pad = (value, width = 2) => String(value).padStart(width, "0");
	return `taikyoku-game-${`${when.getFullYear()}${pad(when.getMonth() + 1)}${pad(when.getDate())}-${pad(when.getHours())}${pad(when.getMinutes())}${pad(when.getSeconds())}`}-move-${moveNumber}.${format}`;
}
// src/game/state_types.ts
var PREFS_KEY = "taikyokushogi.prefs.v1";
var GAMES_KEY = "taikyokushogi.games.v1";
var THEMES_KEY = "taikyokushogi.themes.v1";
var sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
/** Remove duplicate moves (same endpoints/promotion/mid-square) from a list. */
function dedupeMoves(moves) {
	const seen = /* @__PURE__ */ new Set();
	return moves.filter((m) => {
		const from = m.from ?? [0, 0];
		const key = `${from[0]},${from[1]}→${m.to[0]},${m.to[1]}:${m.promotion}:${m.mid_sq ?? ""}`;
		if (seen.has(key)) return false;
		seen.add(key);
		return true;
	});
}
function errorText(err) {
	if (err instanceof Error) return err.message;
	return String(err);
}
// src/game/themes.ts
/**
* Theme definitions and validation.
*
* A theme is plain JSON: it maps to one of the page colour schemes in
* `styles/vars.css` and carries every colour the canvas renderer needs for
* the board, pieces and highlights. Custom themes are loaded from a file or
* pasted as JSON, validated with Zod, and persisted in localStorage. The
* public format is documented in docs/THEMES.md.
*/
var THEME_SCHEMES = [
	"auto",
	"dark",
	"light",
	"parchment",
	"midnight",
	"forest",
	"crimson",
	"solar"
];
var BOARD_STYLES = [
	"classic",
	"plain",
	"contrast"
];
var PIECE_STYLES = [
	"classic",
	"flat",
	"outline"
];
var color = string().min(1).max(64).regex(/^(#[0-9a-f]{3,8}|rgba?\([^)]*\)|[a-zA-Z]+)$/, "Use a hex colour (#rrggbb), rgb()/rgba(), or a CSS colour name");
var themeSchema = object({
	id: string().min(1).max(64).regex(/^[a-zA-Z0-9_-]+$/, "Use letters, digits, - or _"),
	name: string().min(1).max(60),
	scheme: _enum(THEME_SCHEMES),
	boardStyle: _enum(BOARD_STYLES),
	pieceStyle: _enum(PIECE_STYLES),
	colors: object(Object.fromEntries([
		"boardLight",
		"boardDark",
		"grid",
		"bg",
		"pieceLight",
		"pieceDark",
		"pieceInk",
		"promotedInk",
		"pieceBorder",
		"coord",
		"select",
		"legalEmpty",
		"legalCapture",
		"lastMove",
		"hover",
		"inspect"
	].map((key) => [key, color])))
});
/** Parse an unknown value (e.g. file contents) into a validated Theme. */
function parseTheme(value) {
	const result = themeSchema.safeParse(value);
	return result.success ? result.data : null;
}
/** Pretty-printed JSON ready to download, paste into docs, or share. */
function themeToJson(theme) {
	return `${JSON.stringify(theme, null, 2)}\n`;
}
var BASE_COLORS = {
	boardLight: "#d8b87a",
	boardDark: "#d1ae6d",
	grid: "rgba(0, 0, 0, 0.65)",
	bg: "#0a0a1a",
	pieceLight: "#ddd190",
	pieceDark: "#d3ae5f",
	pieceInk: "#000000",
	promotedInk: "#b40100",
	pieceBorder: "#000000",
	coord: "#888888",
	select: "#ffd700",
	legalEmpty: "rgba(92, 184, 92, 0.55)",
	legalCapture: "rgba(217, 83, 79, 0.55)",
	lastMove: "rgba(74, 144, 217, 0.45)",
	hover: "rgba(255, 215, 0, 0.20)",
	inspect: "#4ad9d9"
};
function make(id, name, overrides = {}, boardStyle = "classic", pieceStyle = "classic") {
	return {
		id,
		name,
		scheme: id,
		boardStyle,
		pieceStyle,
		colors: {
			...BASE_COLORS,
			...overrides
		}
	};
}
/** Themes available without importing anything. Order drives the Theme button. */
var BUILTIN_THEMES = [
	make("auto", "Auto"),
	make("dark", "Dark"),
	make("light", "Light", {
		bg: "#e8eaf0",
		grid: "rgba(0, 0, 0, 0.35)",
		coord: "#5a6070"
	}),
	make("parchment", "Parchment", {
		boardLight: "#efe9d8",
		boardDark: "#d2c7a8",
		bg: "#e6dfcc",
		grid: "rgba(60, 50, 30, 0.45)",
		pieceLight: "#efe5bd",
		pieceDark: "#d9c894",
		coord: "#6a6356",
		select: "#c47a2c"
	}),
	make("midnight", "Midnight", {
		boardLight: "#34426b",
		boardDark: "#283556",
		grid: "rgba(0, 0, 0, 0.5)",
		bg: "#0b1020",
		pieceLight: "#d5dced",
		pieceDark: "#9aa8c8",
		pieceInk: "#111a30",
		promotedInk: "#ff6b6b",
		pieceBorder: "#0b1020",
		coord: "#8a99bd",
		select: "#ffd166",
		legalEmpty: "rgba(72, 219, 181, 0.5)",
		legalCapture: "rgba(255, 107, 107, 0.5)",
		lastMove: "rgba(102, 169, 255, 0.45)",
		hover: "rgba(255, 209, 102, 0.20)",
		inspect: "#48dbfb"
	}),
	make("forest", "Forest", {
		boardLight: "#d3ddb0",
		boardDark: "#b9ca98",
		grid: "rgba(20, 40, 20, 0.5)",
		bg: "#101c14",
		pieceLight: "#ece5bd",
		pieceDark: "#cfc79c",
		pieceInk: "#1a2b1c",
		promotedInk: "#b3402f",
		pieceBorder: "#243b26",
		coord: "#8ba482",
		select: "#f2c14e",
		legalEmpty: "rgba(80, 190, 110, 0.5)",
		legalCapture: "rgba(220, 90, 70, 0.5)",
		lastMove: "rgba(120, 190, 230, 0.45)",
		hover: "rgba(242, 193, 78, 0.2)",
		inspect: "#7ee081"
	}),
	make("crimson", "Crimson", {
		boardLight: "#e9cbb2",
		boardDark: "#d6ae91",
		grid: "rgba(50, 20, 20, 0.5)",
		bg: "#23131a",
		pieceLight: "#f2dec0",
		pieceDark: "#d9bfa1",
		pieceInk: "#32171c",
		promotedInk: "#a3122c",
		pieceBorder: "#3a1e24",
		coord: "#a88b83",
		select: "#ffd166",
		legalEmpty: "rgba(90, 180, 110, 0.5)",
		legalCapture: "rgba(255, 110, 90, 0.5)",
		lastMove: "rgba(120, 170, 230, 0.45)",
		hover: "rgba(255, 209, 102, 0.2)",
		inspect: "#ff9f68"
	}),
	make("solar", "Solar", {
		boardLight: "#f6e3b4",
		boardDark: "#e6cb92",
		bg: "#fdf3dc",
		grid: "rgba(90, 60, 20, 0.45)",
		pieceLight: "#fff4cf",
		pieceDark: "#ecd9a4",
		pieceInk: "#4a3510",
		promotedInk: "#c0431a",
		pieceBorder: "#7a5a24",
		coord: "#7a6640",
		select: "#c47a2c",
		legalEmpty: "rgba(70, 160, 100, 0.5)",
		legalCapture: "rgba(210, 80, 60, 0.5)",
		lastMove: "rgba(90, 150, 210, 0.45)",
		hover: "rgba(196, 122, 44, 0.2)",
		inspect: "#3a8fb7"
	})
];
/** A starting point for the "copy template" button and docs/THEMES.md. */
function themeTemplate() {
	const base = BUILTIN_THEMES[3] ?? BUILTIN_THEMES[0];
	if (!base) throw new Error("No built-in themes are available");
	return {
		...base,
		id: "my-theme",
		name: "My theme",
		colors: { ...base.colors }
	};
}
/** Resolve a theme id against the built-ins and the user's imported themes. */
function resolveTheme(id, custom = []) {
	const fallback = BUILTIN_THEMES[0];
	if (!fallback) throw new Error("No built-in themes are available");
	return BUILTIN_THEMES.find((t) => t.id === id) ?? custom.find((t) => t.id === id) ?? fallback;
}
/** True when `id` names an existing built-in or imported theme. */
function isThemeId(id, custom = []) {
	return BUILTIN_THEMES.some((t) => t.id === id) || custom.some((t) => t.id === id);
}
/** Blend two hex colours; used by the "contrast" board style. */
function mixHex(a, b, t) {
	const parse = (hex) => {
		const m = /^#([0-9a-f]{6})$/i.exec(hex);
		if (!m) return null;
		const value = m[1];
		if (!value) return null;
		const n = Number.parseInt(value, 16);
		return [
			n >> 16 & 255,
			n >> 8 & 255,
			n & 255
		];
	};
	const ca = parse(a);
	const cb = parse(b);
	if (!ca || !cb) return a;
	return `#${ca.map((v, i) => Math.round(v + ((cb[i] ?? 0) - v) * Math.min(1, Math.max(0, t)))).map((v) => v.toString(16).padStart(2, "0")).join("")}`;
}
var MIN_ZOOM = .3;
var MAX_ZOOM = 1.8;
/** Canvas size for a zoom factor. Mirrors renderer.layoutFor (kept here so
*  the view helpers stay free of canvas/DOM imports). */
function layoutWidth(zoom) {
	const cell = Math.max(8, Math.round(28 * zoom));
	return Math.max(10, Math.round(18 * zoom)) * 2 + cell * 36;
}
/** Largest zoom whose board fits `available` CSS pixels (mobile "Fit" button). */
function fitZoom(available) {
	if (!Number.isFinite(available) || available <= 0) return 1;
	let zoom = clampZoom((available - 8) / 1044);
	while (zoom > .3 && layoutWidth(zoom) > available) zoom = Math.max(MIN_ZOOM, zoom - .01);
	return Math.floor(zoom * 100) / 100;
}
/** Map a board square to its on-screen square (flip = 180° rotation). */
function toViewSquare([r, c], flip) {
	return flip ? [35 - r, 35 - c] : [r, c];
}
/** Map an on-screen square back to the engine's board coordinates. */
function fromViewSquare([vr, vc], flip) {
	return flip ? [35 - vr, 35 - vc] : [vr, vc];
}
function clampZoom(zoom) {
	if (!Number.isFinite(zoom)) return 1;
	return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom));
}
function sideName(color) {
	return color === 0 ? "Black" : "White";
}
/** Human-readable text for the `game_result` field. */
function describeResult(result) {
	switch (result) {
		case "black_wins": return "Black wins";
		case "white_wins": return "White wins";
		case "draw": return "Draw";
		default: return "";
	}
}
/** Consecutive no-progress plies after which the engine declares a draw. */
var NO_PROGRESS_DRAW_PLIES = 1e3;
/** Short tag for the draw rule the board reports, if any. */
function drawReason(board) {
	if (board.repetition_reached) return "repetition";
	if (board.no_progress_plies >= 1e3) return "no-progress";
	return null;
}
/**
* Human-readable result that also names the draw rule when the engine says so.
*
* The plain [`describeResult`] stays for history/export code that only has the
* wire string; the info panel and the game-over banner use this variant so a
* draw reports whether it was threefold repetition or the no-progress rule.
*/
function describeResultDetailed(result, board) {
	if (result !== "draw") return describeResult(result);
	const reason = drawReason(board);
	if (reason === "repetition") return "Draw by threefold repetition";
	if (reason === "no-progress") return "Draw by no progress";
	return "Draw";
}
/** "+12" / "-7" / "0". */
function formatScore(score) {
	return score > 0 ? `+${score}` : String(score);
}
/**
* Fraction of the evaluation bar occupied by Black, in [0, 100].
*
* `score` is the engine's material score from Black's perspective (pawn =
* 500). `cap` is the score that fills the bar completely; Taikyoku pieces
* range up to ~20,000, so 10,000 gives a readable bar for normal games while
* still saturating on huge material swings.
*/
function evalBarShare(score, cap = 1e4) {
	if (!Number.isFinite(score)) return 50;
	return 50 + Math.max(-1, Math.min(1, score / cap)) * 50;
}
/** Compact node counts: 12, 4.3k, 1.2M. */
function formatNodes(nodes) {
	if (nodes >= 1e6) return `${(nodes / 1e6).toFixed(1)}M`;
	if (nodes >= 1e3) return `${(nodes / 1e3).toFixed(1)}k`;
	return String(nodes);
}
/** Convert the material score history into chart coordinates. */
function chartPoints(values, width, height, padding = 3) {
	if (values.length === 0) return [];
	const maxAbs = Math.max(1, ...values.map((v) => Math.abs(v)));
	const usableW = Math.max(1, width - padding * 2);
	const usableH = Math.max(1, height - padding * 2);
	const step = values.length > 1 ? usableW / (values.length - 1) : 0;
	return values.map((v, i) => ({
		x: padding + i * step,
		y: padding + usableH / 2 - v / maxAbs * (usableH / 2)
	}));
}
// src/game/state.ts
/**
* Game state machine.
*
* Owns the authoritative board state and exposes actions that synchronise
* with the backend and update the UI subscription. All network errors are
* converted into a `message` shown by the panels instead of throwing into
* the void.
*/
var GameState = class {
	board = null;
	selectedSq = null;
	legalMoves = [];
	lastMoveFrom = null;
	lastMoveTo = null;
	settings = {
		mode: "human_vs_ai",
		humanColor: 0,
		aiDepth: 3,
		useKanji: true,
		flip: false,
		zoom: 1,
		autoPlay: false,
		showEvalBar: true,
		showLegal: true,
		showCoords: true,
		theme: "auto",
		dragMove: true,
		evalSide: "right",
		controllers: ["human", "ai"],
		controllerDepth: [3, 3],
		useControllers: false
	};
	/** Arrows shown on the annotation overlay (analysis best move / candidates). */
	analysisArrows = [];
	/** Pending on-board promotion choice. */
	promotionChoice = null;
	/** Move list and score history used by the review/scrub UI. */
	history = null;
	/** Longest game seen in this session (timeline length for the slider). */
	timelineLen = 0;
	/** Continuous analysis job (client-side polling of /api/search). */
	analysisActive = false;
	analysisStatus = "Ready";
	analysisElapsedMs = 0;
	analysisPv = [];
	analysisRootMoves = [];
	analysisSettings = {
		depth: 4,
		timeMs: 3e3,
		cpuPercent: 100,
		lines: 3
	};
	analysisEpoch = 0;
	/** Keyboard cursor on the board (board coordinates, not view coordinates). */
	cursor = [24, 18];
	constructor() {
		this.loadCustomThemes();
		this.loadPrefs();
		this.loadGames();
	}
	/** Engine metadata, fetched once at startup. */
	engineInfo = null;
	/** Latest static evaluation (embedded in every board snapshot). */
	evalInfo = null;
	/** Telemetry of the most recent search. */
	lastSearch = null;
	/** Ring of recent searches for the diagnostics charts (newest last). */
	searchHistory = [];
	/** Piece the user clicked, with database details. */
	inspection = null;
	/** Transient user-facing message. */
	message = null;
	/** True while a network request is in flight. */
	busy = false;
	/** Browser-local game library. */
	games = [];
	/** Themes imported by the user (validated with Zod). */
	customThemes = [];
	listeners = /* @__PURE__ */ new Set();
	pieceCache = /* @__PURE__ */ new Map();
	aiPending = false;
	autoLoopActive = false;
	loadPrefs() {
		if (typeof localStorage === "undefined") return;
		try {
			const raw = localStorage.getItem(PREFS_KEY);
			if (!raw) return;
			const saved = JSON.parse(raw);
			if (typeof saved.useKanji === "boolean") this.settings.useKanji = saved.useKanji;
			if (typeof saved.flip === "boolean") this.settings.flip = saved.flip;
			if (typeof saved.zoom === "number" && saved.zoom >= .7) this.settings.zoom = clampZoom(saved.zoom);
			if (typeof saved.showEvalBar === "boolean") this.settings.showEvalBar = saved.showEvalBar;
			if (typeof saved.showLegal === "boolean") this.settings.showLegal = saved.showLegal;
			if (typeof saved.showCoords === "boolean") this.settings.showCoords = saved.showCoords;
			if (typeof saved.theme === "string" && isThemeId(saved.theme, this.customThemes)) this.settings.theme = saved.theme;
			if (typeof saved.dragMove === "boolean") this.settings.dragMove = saved.dragMove;
			if (saved.evalSide === "left" || saved.evalSide === "right") this.settings.evalSide = saved.evalSide;
			if (Array.isArray(saved.controllers) && saved.controllers.every((c) => c === "human" || c === "ai" || c === "random")) {
				this.settings.controllers = [saved.controllers[0], saved.controllers[1]];
				this.settings.useControllers = true;
			}
			if (Array.isArray(saved.controllerDepth) && saved.controllerDepth.length === 2) this.settings.controllerDepth = [Math.max(0, Math.min(12, Number(saved.controllerDepth[0]) || 0)), Math.max(0, Math.min(12, Number(saved.controllerDepth[1]) || 0))];
		} catch {}
	}
	savePrefs() {
		if (typeof localStorage === "undefined") return;
		const prefs = {
			useKanji: this.settings.useKanji,
			flip: this.settings.flip,
			zoom: this.settings.zoom,
			showEvalBar: this.settings.showEvalBar,
			showLegal: this.settings.showLegal,
			showCoords: this.settings.showCoords,
			theme: this.settings.theme,
			dragMove: this.settings.dragMove,
			evalSide: this.settings.evalSide,
			controllers: [...this.settings.controllers],
			controllerDepth: [...this.settings.controllerDepth],
			useControllers: this.settings.useControllers
		};
		try {
			localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
		} catch {}
	}
	loadGames() {
		if (typeof localStorage === "undefined") return;
		try {
			const raw = localStorage.getItem(GAMES_KEY);
			const parsed = raw ? JSON.parse(raw) : [];
			this.games = Array.isArray(parsed) ? parsed : [];
		} catch {
			this.games = [];
		}
	}
	persistGames() {
		if (typeof localStorage === "undefined") return;
		try {
			localStorage.setItem(GAMES_KEY, JSON.stringify(this.games));
		} catch {}
	}
	/** The fully resolved active theme (built-in or imported). */
	get activeTheme() {
		return resolveTheme(this.settings.theme, this.customThemes);
	}
	/** Every theme selectable in the Appearance panel. */
	get allThemes() {
		return [...BUILTIN_THEMES, ...this.customThemes];
	}
	loadCustomThemes() {
		if (typeof localStorage === "undefined") return;
		try {
			const raw = localStorage.getItem(THEMES_KEY);
			const parsed = raw ? JSON.parse(raw) : [];
			if (!Array.isArray(parsed)) return;
			this.customThemes = parsed.map((t) => parseTheme(t)).filter((t) => t !== null && !BUILTIN_THEMES.some((b) => b.id === t.id));
		} catch {
			this.customThemes = [];
		}
	}
	persistCustomThemes() {
		if (typeof localStorage === "undefined") return;
		try {
			localStorage.setItem(THEMES_KEY, JSON.stringify(this.customThemes));
		} catch {}
	}
	/** Select a built-in or imported theme by id. */
	setTheme(id) {
		if (!isThemeId(id, this.customThemes)) return;
		this.settings.theme = id;
		this.savePrefs();
		this.notify();
	}
	/** Toolbar Theme button: walk every available theme, then wrap around. */
	cycleTheme() {
		const ids = this.allThemes.map((t) => t.id);
		const index = ids.indexOf(this.settings.theme);
		this.setTheme(ids[(index < 0 ? 0 : index + 1) % ids.length] ?? "auto");
	}
	/** Add or replace an imported theme and make it active. */
	addCustomTheme(theme) {
		const valid = parseTheme(theme);
		if (!valid || BUILTIN_THEMES.some((t) => t.id === valid.id)) return false;
		this.customThemes = [...this.customThemes.filter((t) => t.id !== valid.id), valid];
		this.persistCustomThemes();
		this.setTheme(valid.id);
		return true;
	}
	deleteCustomTheme(id) {
		const next = this.customThemes.filter((t) => t.id !== id);
		if (next.length === this.customThemes.length) return;
		this.customThemes = next;
		this.persistCustomThemes();
		if (this.settings.theme === id) this.setTheme("auto");
		this.notify();
	}
	/** Import a theme from pasted/file JSON. Returns a human-readable error. */
	importThemeJson(json) {
		let value;
		try {
			value = JSON.parse(json);
		} catch {
			return {
				ok: false,
				error: "Invalid JSON — check for a missing comma or quote."
			};
		}
		const theme = parseTheme(value);
		if (!theme) return {
			ok: false,
			error: "Theme format invalid. See “Theme format” in Help."
		};
		if (!this.addCustomTheme(theme)) return {
			ok: false,
			error: "That id belongs to a built-in theme; choose another."
		};
		return {
			ok: true,
			name: theme.name
		};
	}
	/** JSON of the active theme, ready to download or copy. */
	exportThemeJson() {
		return themeToJson(this.activeTheme);
	}
	/** Restore the default theme (keeps imported themes in the library). */
	resetTheme() {
		this.setTheme("auto");
	}
	/** Enable/disable drag-to-move. Click-click and keyboard always keep working. */
	setDragMove(on) {
		this.settings.dragMove = on;
		this.savePrefs();
		this.notify();
	}
	/** Save the current appearance as a new custom theme under `id`/`name`. */
	saveCurrentAsTheme(id, name) {
		const current = this.activeTheme;
		return this.addCustomTheme({
			...current,
			id,
			name,
			colors: { ...current.colors }
		});
	}
	/** Save the current TSFEN under a name in the browser game library. */
	saveToLibrary(name) {
		const tsfen = this.board?.tsfen;
		if (!tsfen) return;
		const clean = name.trim() || `Game ${this.games.length + 1}`;
		this.games = [{
			name: clean,
			tsfen,
			savedAt: Date.now()
		}, ...this.games.filter((g) => g.name !== clean)];
		this.persistGames();
		this.setMessage(`Saved “${clean}” to the game library`, "success");
		this.notify();
	}
	/** Load a library entry onto the server board. */
	async loadFromLibrary(name) {
		const game = this.games.find((g) => g.name === name);
		if (!game) return;
		await this.load(game.tsfen);
	}
	deleteFromLibrary(name) {
		this.games = this.games.filter((g) => g.name !== name);
		this.persistGames();
		this.notify();
	}
	subscribe(fn) {
		this.listeners.add(fn);
		return () => {
			this.listeners.delete(fn);
		};
	}
	notify() {
		for (const fn of this.listeners) fn();
	}
	/** Keep the last 60 searches for the diagnostics charts. */
	recordSearch(s) {
		this.searchHistory.push({ ...s });
		if (this.searchHistory.length > 60) this.searchHistory.shift();
	}
	setMessage(text, kind = "info") {
		this.message = {
			text,
			kind
		};
	}
	/** Public helper so UI actions (copy, download…) can surface feedback. */
	announce(text, kind = "info") {
		this.setMessage(text, kind);
		this.notify();
	}
	/** Enable/disable the auto-play loop and kick it when enabling. */
	setAutoPlay(on) {
		this.settings.autoPlay = on;
		this.notify();
		if (on) this.kickAutoLoop();
	}
	/** Refresh the move log / score history used by review and the chart. */
	async refreshHistory() {
		try {
			this.history = await fetchHistory();
			this.notify();
		} catch {
			this.history = null;
		}
	}
	/** Update derived eval info from a fresh board snapshot. */
	syncEval() {
		if (!this.board) return;
		this.evalInfo = {
			eval_score: this.board.eval_score,
			material_score: this.board.material_score,
			black_pieces: this.board.black_pieces,
			white_pieces: this.board.white_pieces,
			side_to_move: this.board.side_to_move
		};
	}
	applyBoard(board) {
		this.board = board;
		this.inspection = null;
		this.analysisArrows = [];
		this.analysisRootMoves = [];
		this.analysisPv = [];
		this.promotionChoice = null;
		this.syncEval();
		this.timelineLen = Math.max(this.timelineLen, board.move_log.length);
		this.refreshHistory();
		if (this.analysisActive) {
			this.analysisEpoch += 1;
			this.runAnalysisLoop(this.analysisEpoch);
		}
		if (board.game_over) {
			this.settings.autoPlay = false;
			const result = describeResultDetailed(board.game_result, board) || "game over";
			this.setMessage(`Game over — ${result}`, "success");
		}
		this.notify();
	}
	/** Initialise or reload the board from the backend. */
	async init() {
		this.busy = true;
		this.notify();
		try {
			const [board, engine] = await Promise.all([fetchState(), fetchEngineInfo().catch(() => null)]);
			if (engine) this.engineInfo = engine;
			this.selectedSq = null;
			this.legalMoves = [];
			this.lastMoveFrom = null;
			this.lastMoveTo = null;
			this.lastSearch = null;
			this.applyBoard(board);
			this.setMessage("Ready", "info");
		} catch (err) {
			this.setMessage(errorText(err), "error");
			this.notify();
			throw err;
		} finally {
			this.busy = false;
			this.notify();
		}
		this.kickAutoLoop();
	}
	/** Start a new game. */
	async reset() {
		this.busy = true;
		this.notify();
		try {
			await newGame();
			this.timelineLen = 0;
			this.selectedSq = null;
			this.legalMoves = [];
			this.lastMoveFrom = null;
			this.lastMoveTo = null;
			this.lastSearch = null;
			const board = await fetchState();
			this.applyBoard(board);
			this.setMessage("New game", "success");
		} catch (err) {
			this.setMessage(errorText(err), "error");
		} finally {
			this.busy = false;
			this.notify();
		}
		this.kickAutoLoop();
	}
	/** Toggle piece symbol mode between kanji and English abbreviations. */
	toggleKanji() {
		this.settings.useKanji = !this.settings.useKanji;
		this.savePrefs();
		this.notify();
	}
	/** Rotate the board 180°. */
	toggleFlip() {
		this.settings.flip = !this.settings.flip;
		this.savePrefs();
		this.notify();
	}
	/** Show/hide the evaluation bar under the board. */
	toggleEvalBar() {
		this.settings.showEvalBar = !this.settings.showEvalBar;
		this.savePrefs();
		this.notify();
	}
	/** Show/hide legal-move markers. */
	toggleLegal() {
		this.settings.showLegal = !this.settings.showLegal;
		this.savePrefs();
		this.notify();
	}
	/** Show/hide board coordinates. */
	toggleCoords() {
		this.settings.showCoords = !this.settings.showCoords;
		this.savePrefs();
		this.notify();
	}
	/** Switch between the quick Mode dropdown and the Players panel. */
	setUseControllers(on) {
		this.settings.useControllers = on;
		this.settings.autoPlay = false;
		this.savePrefs();
		this.notify();
	}
	/** True when neither side is human (AI vs AI / Random vs Random). */
	computerControlled() {
		if (this.settings.useControllers) return this.settings.controllers.every((c) => c !== "human");
		return this.settings.mode === "ai_vs_ai" || this.settings.mode === "random_vs_random";
	}
	/** Set one side's driver from the Players panel. */
	setController(color, kind) {
		this.settings.controllers[color] = kind;
		this.settings.useControllers = true;
		this.savePrefs();
		this.notify();
		this.kickAutoLoop();
	}
	/** Set one side's AI search depth from the Players panel. */
	setControllerDepth(color, depth) {
		this.settings.controllerDepth[color] = Math.max(0, Math.min(12, depth || 0));
		this.savePrefs();
		this.notify();
	}
	/** Move the vertical evaluation bar between the right and left edges. */
	toggleEvalSide() {
		this.settings.evalSide = this.settings.evalSide === "right" ? "left" : "right";
		this.savePrefs();
		this.notify();
	}
	/** `persist=false` is used by the automatic mobile fit so a small-screen
	*  zoom never gets restored on a desktop with a completely different size. */
	setZoom(zoom, persist = true) {
		this.settings.zoom = clampZoom(zoom);
		if (persist) this.savePrefs();
		this.notify();
	}
	/** Move the keyboard cursor by a board-space delta; clamped at the edges. */
	moveCursor(dRow, dCol) {
		this.cursor = [Math.max(0, Math.min(35, this.cursor[0] + dRow)), Math.max(0, Math.min(35, this.cursor[1] + dCol))];
		this.notify();
		return this.cursor;
	}
	/** Undo the last `plies` moves. */
	async undo(plies = 1) {
		if (!this.board) return;
		this.busy = true;
		this.notify();
		try {
			const res = await undo(plies);
			if (res.ok && res.board) {
				this.lastMoveFrom = null;
				this.lastMoveTo = null;
				this.lastSearch = null;
				this.applyBoard(res.board);
				this.setMessage(`Undid ${res.undone_plies} move(s)`, "success");
				this.settings.autoPlay = false;
			} else this.setMessage(res.error ?? "Nothing to undo", "error");
		} catch (err) {
			this.setMessage(errorText(err), "error");
		} finally {
			this.busy = false;
			this.notify();
		}
	}
	/** Redo plies that were undone. */
	async forward(plies = 1) {
		if (!this.board) return;
		this.busy = true;
		this.notify();
		try {
			const res = await forward(plies);
			if (res.board) this.applyBoard(res.board);
			this.setMessage(res.error ?? `Forward ${plies} ply/plies`, res.ok ? "success" : "error");
		} catch (err) {
			this.setMessage(errorText(err), "error");
		} finally {
			this.busy = false;
			this.notify();
		}
	}
	/** Jump to an absolute ply (0 = starting position). */
	async gotoPly(ply) {
		if (!this.board) return;
		this.busy = true;
		this.notify();
		try {
			const res = await gotoPly(Math.max(0, Math.round(ply)));
			if (res.board) this.applyBoard(res.board);
			this.setMessage(res.error ?? `Jumped to ply ${res.ply}`, res.ok ? "success" : "error");
		} catch (err) {
			this.setMessage(errorText(err), "error");
		} finally {
			this.busy = false;
			this.notify();
		}
	}
	/** Select a square and fetch its legal moves. */
	async select(r, c) {
		if (!this.board) return;
		this.selectedSq = [r, c];
		this.notify();
		try {
			const resp = await fetchMoves(r, c);
			if (this.selectedSq?.[0] !== r || this.selectedSq?.[1] !== c) return;
			this.legalMoves = resp.moves;
		} catch (err) {
			this.legalMoves = [];
			this.setMessage(errorText(err), "error");
		}
		this.notify();
	}
	clearSelection() {
		this.selectedSq = null;
		this.legalMoves = [];
		this.notify();
	}
	/**
	* Inspect the piece on a square: shows name/value/movement data in the
	* sidebar regardless of which side is to move.
	*/
	async inspect(r, c) {
		const piece = this.board?.board[r]?.[c] ?? null;
		if (!piece) {
			this.clearInspection();
			return;
		}
		const cached = this.pieceCache.get(piece.piece) ?? null;
		this.inspection = {
			square: [r, c],
			piece,
			info: cached
		};
		this.notify();
		if (cached) return;
		try {
			const info = await pieceInfo(piece.piece);
			this.pieceCache.set(piece.piece, info);
			if (this.inspection?.piece.piece === piece.piece) this.inspection = {
				...this.inspection,
				info
			};
		} catch (err) {
			if (err instanceof ApiError && err.status === 404) {} else this.setMessage(errorText(err), "error");
		}
		this.notify();
	}
	setPromotionChoice(choice) {
		this.promotionChoice = choice;
		this.notify();
	}
	clearInspection() {
		if (!this.inspection) return;
		this.inspection = null;
		this.notify();
	}
	/** Execute a human move. */
	async play(fr, fc, tr, tc, promotion, mid_sq) {
		if (!this.board || this.board.game_over || this.busy) return;
		this.selectedSq = null;
		this.legalMoves = [];
		try {
			const resp = await sendMove([fr, fc], [tr, tc], promotion, mid_sq);
			if (resp.ok && resp.board) {
				this.lastMoveFrom = resp.last_move?.from ?? null;
				this.lastMoveTo = resp.last_move?.to ?? null;
				this.applyBoard(resp.board);
			} else {
				this.setMessage(resp.error ?? "Illegal move", "error");
				this.notify();
			}
		} catch (err) {
			this.setMessage(errorText(err), "error");
			this.notify();
		}
		this.kickAutoLoop();
	}
	/** Ask the AI to move once (public API used by the UI buttons). */
	async aiMove(depth, timeLimit) {
		await this.aiMoveOnce(depth, timeLimit);
		this.kickAutoLoop();
	}
	/** Run an analysis search without touching the board. */
	async analyze(depth, timeLimit = 1e4) {
		if (!this.board || this.busy) return;
		this.busy = true;
		this.notify();
		try {
			const resp = await analyze(depth ?? Math.max(1, this.settings.aiDepth), timeLimit);
			if (resp.best_move) {
				this.lastSearch = {
					depth: resp.depth,
					score: resp.score,
					nodes: resp.nodes,
					time_ms: resp.time_ms,
					hashfull: resp.hashfull
				};
				this.recordSearch(this.lastSearch);
				this.applyAnalysisResult(resp);
				this.analysisStatus = `Ready · d${resp.depth} · ${resp.nodes.toLocaleString()} nodes`;
				const [fr, fc] = resp.best_move.from ?? [0, 0];
				const [tr, tc] = resp.best_move.to;
				this.setMessage(`Analysis d${resp.depth}: best ${fr},${fc}→${tr},${tc} (${resp.score})`, "info");
			} else this.setMessage("Analysis returned no move (time limit?)", "error");
		} catch (err) {
			this.setMessage(errorText(err), "error");
		} finally {
			this.busy = false;
			this.notify();
		}
	}
	/** Turn a search response into overlay arrows and a lightweight PV. */
	applyAnalysisResult(resp) {
		const lines = Math.max(1, this.analysisSettings.lines);
		this.analysisPv = dedupeMoves(resp.pv).slice(0, lines);
		this.analysisRootMoves = resp.root_moves ?? [];
		const moves = this.analysisRootMoves.length ? this.analysisRootMoves.slice(0, lines).map((c) => c.mv) : this.analysisPv.length ? this.analysisPv : resp.best_move ? [resp.best_move] : [];
		this.analysisArrows = moves.map((m, index) => {
			const from = m.from ?? [0, 0];
			const mid = m.mid_sq;
			return {
				from: [from[0], from[1]],
				to: [m.to[0], m.to[1]],
				via: mid == null ? null : [Math.floor(mid / 36), mid % 36],
				best: index === 0
			};
		});
		if (resp.best_move) {
			this.lastSearch = {
				depth: resp.depth,
				score: resp.score,
				nodes: resp.nodes,
				time_ms: resp.time_ms,
				hashfull: resp.hashfull
			};
			this.recordSearch(this.lastSearch);
		}
	}
	/** Start a continuous analysis loop (client-side job over /api/search). */
	startAnalysis() {
		if (this.analysisActive) return;
		this.setAutoPlay(false);
		this.analysisActive = true;
		this.analysisEpoch += 1;
		this.analysisStatus = "Starting engine…";
		this.analysisElapsedMs = 0;
		this.notify();
		this.runAnalysisLoop(this.analysisEpoch);
	}
	/** Toolbar button: start continuous analysis, or stop it if already on. */
	toggleAnalysis() {
		if (this.analysisActive) this.stopAnalysis();
		else this.startAnalysis();
	}
	stopAnalysis() {
		if (!this.analysisActive) return;
		this.analysisEpoch += 1;
		this.analysisActive = false;
		this.analysisStatus = "Analysis paused";
		this.notify();
	}
	restartAnalysis() {
		if (!this.analysisActive) {
			this.startAnalysis();
			return;
		}
		this.analysisEpoch += 1;
		this.analysisStatus = "Applying settings…";
		this.notify();
		this.runAnalysisLoop(this.analysisEpoch);
	}
	setAnalysisSetting(key, value) {
		if (key === "depth") this.analysisSettings.depth = Math.max(1, Math.min(12, Number(value) || 1));
		else this.analysisSettings[key] = value;
		this.notify();
	}
	async runAnalysisLoop(epoch) {
		const started = Date.now();
		while (this.analysisActive && epoch === this.analysisEpoch && this.board) {
			const { depth, timeMs, cpuPercent } = this.analysisSettings;
			const budget = Math.max(200, Math.round(timeMs * cpuPercent / 100));
			this.analysisStatus = `Analyzing d${depth} · ${budget} ms`;
			this.notify();
			try {
				const resp = await analyze(depth, budget);
				if (!this.analysisActive || epoch !== this.analysisEpoch) return;
				this.applyAnalysisResult(resp);
				this.analysisElapsedMs = Date.now() - started;
				this.analysisStatus = `Ready · d${resp.depth} · ${resp.nodes.toLocaleString()} nodes`;
			} catch (err) {
				if (epoch !== this.analysisEpoch) return;
				this.analysisStatus = `Analysis failed: ${errorText(err)}`;
				this.analysisActive = false;
			}
			this.notify();
			await new Promise((resolve) => setTimeout(resolve, 0));
		}
	}
	/** Save the current position and return the TSFEN payload. */
	async save() {
		try {
			const saved = await saveGame();
			this.setMessage(`Saved position (${saved.tsfen.length} chars)`, "success");
			return saved;
		} catch (err) {
			this.setMessage(errorText(err), "error");
			return null;
		} finally {
			this.notify();
		}
	}
	/** Load a position from TSFEN. */
	async load(tsfen) {
		this.busy = true;
		this.notify();
		try {
			const board = await loadGame(tsfen.trim());
			this.selectedSq = null;
			this.legalMoves = [];
			this.lastMoveFrom = null;
			this.lastMoveTo = null;
			this.lastSearch = null;
			this.applyBoard(board);
			this.setMessage("Position loaded", "success");
			this.settings.autoPlay = false;
			return true;
		} catch (err) {
			this.setMessage(errorText(err), "error");
			return false;
		} finally {
			this.busy = false;
			this.notify();
		}
	}
	/** Effective depth: random modes always use depth 0. */
	depthForMode() {
		if (this.settings.useControllers) {
			const side = this.board?.side_to_move ?? 0;
			return this.settings.controllerDepth[side];
		}
		if (this.settings.mode === "human_vs_random" || this.settings.mode === "random_vs_random") return 0;
		return this.settings.aiDepth;
	}
	shouldAutoPlay() {
		if (!this.board || this.board.game_over || this.aiPending) return false;
		const { mode, humanColor, useControllers, controllers } = this.settings;
		const side = this.board.side_to_move;
		if (useControllers) {
			const [black, white] = controllers;
			if ((side === 0 ? black : white) === "human") return false;
			if (black !== "human" && white !== "human") return this.settings.autoPlay;
			return true;
		}
		if (mode === "ai_vs_ai" || mode === "random_vs_random") return this.settings.autoPlay;
		if (mode === "human_vs_random" || mode === "human_vs_ai") return side !== humanColor;
		return false;
	}
	/** Pick one legal move at random and apply it (Random controller). */
	async playRandomOnce() {
		if (!this.board || this.board.game_over || this.aiPending) return false;
		this.aiPending = true;
		this.busy = true;
		this.notify();
		try {
			const legal = await fetchLegalMoves();
			if (!legal.moves.length) return false;
			const move = legal.moves[Math.floor(Math.random() * legal.moves.length)];
			if (!move) return false;
			const from = move.from ?? [0, 0];
			await this.play(from[0], from[1], move.to[0], move.to[1], move.promotion, move.mid_sq ?? null);
			this.setMessage(`Random: ${from[0]},${from[1]}→${move.to[0]},${move.to[1]}`, "info");
			return true;
		} catch (err) {
			this.setMessage(errorText(err), "error");
			return false;
		} finally {
			this.aiPending = false;
			this.busy = false;
			this.notify();
		}
	}
	async aiMoveOnce(depth, timeLimit) {
		if (!this.board || this.board.game_over || this.aiPending) return false;
		this.aiPending = true;
		this.busy = true;
		this.notify();
		try {
			const d = depth ?? this.depthForMode();
			const resp = await sendAiMove(d, timeLimit ?? (d === 0 ? 0 : 3e4));
			if (resp.ok && resp.board) {
				this.lastMoveFrom = resp.last_move?.from ?? null;
				this.lastMoveTo = resp.last_move?.to ?? null;
				this.lastSearch = resp.search ?? null;
				if (this.lastSearch) this.recordSearch(this.lastSearch);
				this.applyBoard(resp.board);
				return true;
			}
			if (resp.error) this.setMessage(resp.error, "error");
			this.settings.autoPlay = false;
			return false;
		} catch (err) {
			this.setMessage(errorText(err), "error");
			this.settings.autoPlay = false;
			return false;
		} finally {
			this.aiPending = false;
			this.busy = false;
			this.notify();
		}
	}
	/** Start the auto-play loop unless one is already running. */
	kickAutoLoop() {
		this.runAutoLoop();
	}
	async runAutoLoop() {
		if (this.autoLoopActive) return;
		this.autoLoopActive = true;
		try {
			while (this.shouldAutoPlay()) {
				await sleep(120);
				const side = this.board?.side_to_move ?? 0;
				if (!((this.settings.useControllers ? this.settings.controllers[side] : "ai") === "random" ? await this.playRandomOnce() : await this.aiMoveOnce())) break;
			}
		} finally {
			this.autoLoopActive = false;
		}
	}
};
// src/data/kanji.ts
/**
* Kanji symbols for all Taikyoku Shogi piece types.
*
* Sources: English names and kanji from the Wikipedia "Game equipment" section
* (https://en.wikipedia.org/wiki/Taikyoku_shogi).  The mapping key is the
* two-letter (or three-letter) abbreviation used internally by the engine.
*/
var KANJI_MAP = {
	K: "王将",
	CP: "太子",
	GG: "大将",
	G: "金将",
	RG: "右将",
	LG: "左将",
	RS: "後旗",
	Q: "奔王",
	FT: "奔獏",
	WO: "鳩槃",
	CD: "鳩盤",
	ED: "地龍",
	FR: "奔鬼",
	HR: "走馬",
	BC: "獣曹",
	LO: "天狗",
	MR: "右山鷲",
	ML: "左山鷲",
	DM: "火鬼",
	W: "鯨鯢",
	RR: "走兎",
	WT: "白虎",
	TS: "玄武",
	L: "香車",
	RV: "反車",
	FG: "香象",
	WE: "白象",
	TD: "山鳩",
	FS: "飛燕",
	CO: "禽吏",
	RA: "雨龍",
	FO: "森鬼",
	MS: "山鹿",
	RP: "走狗",
	RU: "走蛇",
	SS: "横蛇",
	GR: "大鳩",
	RT: "走虎",
	BA: "走熊",
	YA: "夜叉",
	BD: "羅刹",
	GU: "金剛",
	WR: "力士",
	S: "銀将",
	DE: "酔象",
	NK: "近王",
	GC: "金車",
	SI: "横龍",
	RN: "走鹿",
	RW: "走狼",
	BG: "角将",
	RO: "飛将",
	TT: "右虎",
	LT: "左虎",
	RI: "右龍",
	LE: "左龍",
	BO: "獣吏",
	WD: "風龍",
	FP: "奔狗",
	RB: "行鳥",
	OK: "古鵄",
	PC: "孔雀",
	WA: "水龍",
	FI: "火龍",
	C: "銅将",
	PM: "鳳師",
	KM: "麟師",
	SV: "銀車",
	VE: "竪熊",
	N: "桂馬",
	PI: "豚将",
	CG: "鶏将",
	PG: "狗将",
	H: "馬将",
	O: "牛将",
	CN: "中旗",
	SA: "横猪",
	SR: "銀兎",
	GL: "金鹿",
	LN: "獅子",
	CT: "禽曹",
	GS: "大鹿",
	VD: "猛龍",
	WL: "林鬼",
	VG: "副将",
	CI: "石車",
	CE: "雲鷲",
	B: "角行",
	R: "飛車",
	WF: "横狼",
	FC: "飛猫",
	MF: "山鷹",
	VT: "竪虎",
	SO: "兵士",
	LS: "小旗",
	CL: "雲龍",
	CR: "銅車",
	RH: "走車",
	HE: "羊兵",
	VO: "猛牛",
	GD: "大龍",
	GO: "金翅",
	DS: "無明",
	DV: "提婆",
	WC: "木車",
	WH: "白駒",
	DL: "𠵇犬",
	DR: "𠵇犬",
	SM: "横行",
	PR: "踊鹿",
	WB: "水牛",
	FL: "猛豹",
	EG: "猛鷲",
	FD: "飛龍",
	PS: "毒蛇",
	FY: "鳫飛",
	ST: "烏行",
	BI: "盲犬",
	WG: "水将",
	F: "火将",
	PH: "鳳凰",
	KR: "麒麟",
	HM: "鉤行",
	LL: "小亀",
	GT: "大亀",
	CA: "摩羯",
	TC: "瓦車",
	VW: "竪狼",
	SX: "横牛",
	DO: "驢馬",
	FH: "馬麟",
	VB: "猛熊",
	AB: "嗔猪",
	EW: "悪狼",
	WI: "風馬",
	CK: "鶏飛",
	OM: "古猿",
	CC: "淮鶏",
	NB: "北狄",
	SU: "南蛮",
	WS: "西戎",
	ES: "東夷",
	VS: "猛鹿",
	NT: "猛狼",
	TF: "隠狐",
	MT: "中師",
	PE: "鵬師",
	EC: "土車",
	VI: "朱雀",
	BL: "青龍",
	EB: "変狸",
	HO: "騎兵",
	OW: "鴟行",
	CM: "登猿",
	CS: "猫刀",
	SW: "燕羽",
	BM: "盲猿",
	BT: "盲虎",
	OC: "牛車",
	SF: "横飛",
	BB: "盲熊",
	OR: "老鼠",
	SQ: "方行",
	SN: "蟠蛇",
	RD: "臥龍",
	FE: "奔鷲",
	LI: "獅鷹",
	CH: "車兵",
	SL: "横兵",
	VR: "竪兵",
	WN: "風将",
	RE: "川将",
	M: "山将",
	SD: "前旗",
	HS: "馬兵",
	GN: "木将",
	OS: "牛兵",
	EA: "土将",
	BS: "猪兵",
	SG: "石将",
	LP: "豹兵",
	T: "瓦将",
	BE: "熊兵",
	I: "鉄将",
	GE: "大旗",
	GM: "大師",
	RC: "右車",
	LC: "左車",
	MK: "横猿",
	VM: "竪行",
	OX: "飛牛",
	LB: "弩兵",
	VP: "竪狗",
	VH: "竪馬",
	BN: "炮兵",
	DH: "龍馬",
	DK: "龍王",
	SE: "刀兵",
	HF: "角鷹",
	EL: "飛鷲",
	SP: "鎗兵",
	VL: "竪豹",
	TG: "猛虎",
	SC: "弓兵",
	DG: "吼犬",
	LD: "狛犬",
	D: "犬",
	GB: "仲人",
	P: "歩兵",
	ADR: "元龍",
	BBR: "獣鳥",
	BEY: "熊眼",
	BSP: "法性",
	CBG: "弓将",
	CCH: "炮車",
	CDR: "蟠龍",
	CEL: "銅象",
	CNG: "炮将",
	CVL: "騎士",
	DDR: "神龍",
	DSP: "神雀",
	DTI: "神虎",
	DTU: "神亀",
	EKI: "象王",
	FB: "奔猪",
	FBR: "奔熊",
	FBI: "奔翅",
	FCK: "奔鶏",
	FCR: "飛鰐",
	FDG: "奔犬",
	FDR: "奔龍",
	FFI: "奮迅",
	FFR: "奔火",
	FHK: "飛鷹",
	FHO: "奔馬",
	FLE: "奔豹",
	FOI: "火牛",
	FOW: "禽鳥",
	FOX: "奔牛",
	FPI: "奔豚",
	FSE: "奔蛇",
	FSG: "飛鹿",
	FST: "奔鹿",
	FTI: "奔虎",
	FWI: "暴風",
	FWO: "奔狼",
	GBR: "大熊",
	GDE: "大獏",
	GEA: "大鷲",
	GEL: "大象",
	GFO: "大駒",
	GHK: "大鷹",
	GSH: "大鱗",
	GSW: "燕行",
	GTI: "大虎",
	GLE: "大豹",
	GWH: "大鯨",
	GWI: "鴻翼",
	HHO: "天馬",
	HRI: "淮川",
	HT: "四天",
	HTK: "四天王",
	KTE: "教王",
	LAR: "左軍",
	LBG: "弩将",
	LDG: "左犬",
	LIC: "左鉄車",
	LKI: "豹王",
	MBI: "古寺時鳥",
	MCR: "山鶻",
	MTA: "泰山",
	MUG: "雜将",
	MWI: "山母",
	POX: "歬牛",
	PPR: "遊䳇",
	PWO: "毒狼",
	RAR: "右軍",
	RBI: "芦鳥",
	RBO: "走猪",
	RDG: "右犬",
	RDM: "霖鬼",
	RDR: "走龍",
	RHK: "延鷹",
	RIC: "右鉄車",
	RLE: "走豹",
	ROX: "走牛",
	RTI: "走瓦",
	RUB: "行猪",
	SBR: "強熊",
	SCH: "強車",
	SEA: "勁鷲",
	SPE: "石鵬",
	SPG: "鎗将",
	SPT: "霊亀",
	SWG: "刀将",
	THR: "雷走",
	TRT: "宝亀",
	TSO: "虎兵",
	WHR: "歩䳲",
	WST: "仙而鷦",
	WST2: "風鼈"
};
/** Look up the kanji abbreviation for a piece code. */
function pieceKanji(abbrev) {
	return KANJI_MAP[abbrev] ?? abbrev;
}
// src/ui/modal.ts
function openChoiceModal(title, description, options) {
	const dialog = document.getElementById("choice-dialog");
	const titleEl = document.getElementById("choice-title");
	const descEl = document.getElementById("choice-description");
	const list = document.getElementById("choice-options");
	if (!dialog || !titleEl || !descEl || !list) throw new Error("choice-dialog elements missing from index.html");
	return new Promise((resolve) => {
		titleEl.textContent = title;
		descEl.textContent = description;
		list.replaceChildren();
		const listeners = new AbortController();
		const signal = listeners.signal;
		let settled = false;
		const close = (value) => {
			if (settled) return;
			settled = true;
			listeners.abort();
			dialog.close();
			resolve(value);
			dialog.returnValue = "";
		};
		options.forEach((option, index) => {
			const button = document.createElement("button");
			button.type = "button";
			button.value = String(index);
			button.textContent = option.label;
			if (option.detail) button.title = option.detail;
			button.addEventListener("click", () => close(option.value), { signal });
			list.appendChild(button);
		});
		dialog.querySelector(".cancel-row")?.addEventListener("click", () => close(null), { signal });
		const onClose = () => {
			if (!settled) {
				settled = true;
				listeners.abort();
				resolve(null);
			}
		};
		dialog.addEventListener("close", onClose, { signal });
		dialog.showModal();
		list.querySelector("button")?.focus();
	});
}
// src/ui/renderer.ts
/**
* Canvas-based board renderer.
*
* Draws the 36×36 board, pieces, highlights and overlay indicators. Supports
* zooming (cell size scale) and flipping the board 180°.
*/
var BASE_CELL = 28;
var BASE_COORD = 18;
/** Compute the canvas geometry for a zoom factor. */
function layoutFor(zoom) {
	const cell = Math.max(8, Math.round(BASE_CELL * zoom));
	const coord = Math.max(10, Math.round(BASE_COORD * zoom));
	const boardPx = cell * 36;
	return {
		cell,
		coord,
		boardPx,
		width: coord * 2 + boardPx
	};
}
var FALLBACK_THEME = BUILTIN_THEMES[0];
if (!FALLBACK_THEME) throw new Error("No built-in themes are available");
var DEFAULT_THEME = FALLBACK_THEME;
/** Font size for vertical kanji, fitted inside the pentagon.
*
* The glyphs are stacked vertically, so the available height must be shared
* between all characters. Width is capped by the pentagon's narrow bottom,
* and height by its usable body. This keeps kanji proportional to the piece
* at every zoom level (including the small cells used on phones). */
function tokenFontSize(symbol, cell) {
	const len = [...symbol].length;
	const size = cell - Math.max(1, Math.round(cell * .04)) * 2;
	const usableW = size * .72;
	const usableH = size * .78;
	const byWidth = usableW;
	const byHeight = usableH / (len * .92);
	return Math.min(byWidth, byHeight);
}
/** Draw one wooden shogi pentagon with vertically stacked kanji. */
function drawToken(ctx, x, y, cell, color, promoted, symbol, style = "classic", palette = DEFAULT_THEME.colors) {
	const pad = Math.max(1, Math.round(cell * .04));
	const size = cell - pad * 2;
	const left = x + pad;
	const top = y + pad;
	const cx = left + size / 2;
	const cy = top + size / 2;
	const faceDown = color === 1;
	ctx.beginPath();
	if (faceDown) {
		ctx.moveTo(left + size * .14, top);
		ctx.lineTo(left + size * .86, top);
		ctx.lineTo(left + size, top + size * .785);
		ctx.lineTo(cx, top + size);
		ctx.lineTo(left, top + size * .785);
	} else {
		ctx.moveTo(cx, top);
		ctx.lineTo(left + size, top + size * .215);
		ctx.lineTo(left + size * .86, top + size);
		ctx.lineTo(left + size * .14, top + size);
		ctx.lineTo(left, top + size * .215);
	}
	ctx.closePath();
	if (style === "flat") {
		ctx.fillStyle = faceDown ? palette.pieceDark : palette.pieceLight;
		ctx.fill();
	} else if (style === "outline") {
		ctx.fillStyle = palette.bg;
		ctx.fill();
	} else {
		const gradient = ctx.createLinearGradient(left, top, left + size, top + size);
		gradient.addColorStop(0, faceDown ? palette.pieceDark : palette.pieceLight);
		gradient.addColorStop(1, faceDown ? palette.pieceLight : palette.pieceDark);
		ctx.fillStyle = gradient;
		ctx.fill();
	}
	ctx.strokeStyle = palette.pieceBorder;
	ctx.lineWidth = Math.max(.7, cell * (style === "outline" ? .07 : .025));
	ctx.stroke();
	const chars = [...symbol];
	const font = tokenFontSize(symbol, cell);
	const line = font * .92;
	ctx.font = `${font}px "Noto Sans CJK JP", "Yu Gothic", sans-serif`;
	ctx.textAlign = "center";
	ctx.textBaseline = "middle";
	ctx.fillStyle = promoted ? palette.promotedInk : palette.pieceInk;
	ctx.save();
	ctx.translate(cx, cy);
	if (faceDown) ctx.rotate(Math.PI);
	const startY = -((chars.length - 1) * line) / 2;
	chars.forEach((ch, i) => {
		ctx.fillText(ch, 0, startY + i * line, size * .72);
	});
	ctx.restore();
}
function render(ctx, opts) {
	const { state, selectedSq, inspectSq, legalMoves, hoverSq, lastFrom, lastTo, useKanji, flip, showLegal = true, showCoords = true, cursor = null, theme = DEFAULT_THEME } = opts;
	const colors = theme.colors;
	const { cell, coord, boardPx, width } = layoutFor(opts.zoom);
	const W = width;
	const H = width;
	const cellX = (viewCol) => coord + viewCol * cell;
	const cellY = (viewRow) => coord + viewRow * cell;
	const view = (sq) => sq ? toViewSquare(sq, flip) : null;
	ctx.fillStyle = colors.bg;
	ctx.fillRect(0, 0, W, H);
	if (!state.board) {
		ctx.fillStyle = "#999";
		ctx.font = "16px sans-serif";
		ctx.textAlign = "center";
		ctx.textBaseline = "middle";
		ctx.fillText("Loading...", W / 2, H / 2);
		return;
	}
	const lastFromView = view(lastFrom);
	const lastToView = view(lastTo);
	const selectedView = view(selectedSq);
	const inspectView = view(inspectSq);
	const hoverView = view(hoverSq);
	for (let vr = 0; vr < 36; vr++) for (let vc = 0; vc < 36; vc++) {
		const x = cellX(vc);
		const y = cellY(vr);
		const darkSquare = theme.boardStyle === "contrast" ? mixHex(colors.boardDark, "#000000", .22) : colors.boardDark;
		ctx.fillStyle = theme.boardStyle === "plain" || (vr + vc) % 2 === 0 ? colors.boardLight : darkSquare;
		ctx.fillRect(x, y, cell, cell);
		if (lastFromView && lastFromView[0] === vr && lastFromView[1] === vc || lastToView && lastToView[0] === vr && lastToView[1] === vc) {
			ctx.fillStyle = colors.lastMove;
			ctx.fillRect(x, y, cell, cell);
		}
	}
	if (showLegal) for (const m of legalMoves) {
		const [tr, tc] = m.to;
		const [vr, vc] = toViewSquare([tr, tc], flip);
		const x = cellX(vc);
		const y = cellY(vr);
		if (state.board[tr]?.[tc] != null) {
			ctx.fillStyle = colors.legalCapture;
			ctx.fillRect(x, y, cell, cell);
		} else {
			ctx.fillStyle = colors.legalEmpty;
			ctx.beginPath();
			ctx.arc(x + cell / 2, y + cell / 2, Math.max(3, cell * .18), 0, Math.PI * 2);
			ctx.fill();
		}
	}
	for (let br = 0; br < 36; br++) for (let bc = 0; bc < 36; bc++) {
		const piece = state.board[br]?.[bc] ?? null;
		if (!piece) continue;
		const [vr, vc] = toViewSquare([br, bc], flip);
		const x = cellX(vc);
		const y = cellY(vr);
		if (selectedView && selectedView[0] === vr && selectedView[1] === vc) {
			ctx.fillStyle = colors.select;
			ctx.fillRect(x + 2, y + 2, cell - 4, cell - 4);
		}
		if (inspectView && inspectView[0] === vr && inspectView[1] === vc) {
			ctx.strokeStyle = colors.inspect;
			ctx.lineWidth = 2;
			ctx.strokeRect(x + 1, y + 1, cell - 2, cell - 2);
		}
		if (hoverView && hoverView[0] === vr && hoverView[1] === vc && selectedSq === null) {
			ctx.fillStyle = colors.hover;
			ctx.fillRect(x, y, cell, cell);
		}
		const abbrev = piece.piece;
		const promoted = abbrev.startsWith("+");
		const symbol = useKanji ? pieceKanji(promoted ? abbrev.slice(1) : abbrev) : abbrev;
		drawToken(ctx, x, y, cell, piece.color, promoted, symbol, theme.pieceStyle, colors);
	}
	ctx.strokeStyle = colors.grid;
	ctx.lineWidth = Math.max(.6, cell * .022);
	ctx.beginPath();
	for (let i = 0; i <= 36; i++) {
		const p = coord + i * cell;
		ctx.moveTo(p, coord);
		ctx.lineTo(p, coord + boardPx);
		ctx.moveTo(coord, p);
		ctx.lineTo(coord + boardPx, p);
	}
	ctx.stroke();
	if (cursor) {
		const [vr, vc] = toViewSquare(cursor, flip);
		const cx = cellX(vc);
		const cy = cellY(vr);
		ctx.strokeStyle = "#4ad9d9";
		ctx.lineWidth = Math.max(2, cell * .12);
		ctx.strokeRect(cx + 1, cy + 1, cell - 2, cell - 2);
	}
	if (showCoords) {
		ctx.fillStyle = colors.coord;
		ctx.font = `${Math.max(8, Math.round(9 * (cell / BASE_CELL)))}px monospace`;
		ctx.textBaseline = "middle";
		for (let i = 0; i < 36; i++) {
			if ((i + 1) % 6 !== 0 && i !== 35) continue;
			const label = String(flip ? i + 1 : 36 - i);
			const x = cellX(i) + cell / 2;
			const y = cellY(i) + cell / 2;
			ctx.textAlign = "right";
			ctx.fillText(label, coord - 4, y);
			ctx.textAlign = "left";
			ctx.fillText(label, coord + boardPx + 4, y);
			ctx.textAlign = "center";
			ctx.textBaseline = "bottom";
			ctx.fillText(label, x, coord - 4);
			ctx.textBaseline = "top";
			ctx.fillText(label, x, coord + boardPx + 4);
			ctx.textBaseline = "middle";
		}
	}
	if (state.game_over) {
		ctx.fillStyle = "rgba(10,10,26,0.55)";
		ctx.fillRect(coord, coord + boardPx / 2 - 30, boardPx, 60);
		ctx.fillStyle = "#ffd700";
		ctx.font = `bold ${Math.round(cell * .7)}px sans-serif`;
		ctx.textAlign = "center";
		ctx.textBaseline = "middle";
		let label = "GAME OVER";
		if (state.game_result === "draw") {
			const reason = drawReason(state);
			label = reason === "repetition" ? "DRAW · REPETITION" : reason === "no-progress" ? "DRAW · NO PROGRESS" : "DRAW";
		} else if (state.game_result) label = state.game_result.replace("_", " ").toUpperCase();
		ctx.fillText(label, W / 2, coord + boardPx / 2);
	}
}
function renderOverlay(ctx, opts) {
	const { cell, coord, width } = layoutFor(opts.zoom);
	ctx.clearRect(0, 0, width, width);
	const center = (sq) => {
		const [vr, vc] = toViewSquare(sq, opts.flip);
		return {
			x: coord + vc * cell + cell / 2,
			y: coord + vr * cell + cell / 2
		};
	};
	const segment = (from, to, arrow, index) => {
		const a = center(from);
		const b = center(to);
		const dx = b.x - a.x;
		const dy = b.y - a.y;
		const length = Math.hypot(dx, dy);
		if (length < 1) return;
		const ux = dx / length;
		const uy = dy / length;
		const head = Math.max(5, cell * (arrow.best ? .42 : .32));
		const lineWidth = Math.max(2, cell * (arrow.best ? .18 : .12));
		ctx.save();
		ctx.globalAlpha = arrow.best ? .95 : Math.max(.45, .8 - index * .12);
		ctx.strokeStyle = arrow.best ? "#18a36b" : "#3578c5";
		ctx.fillStyle = ctx.strokeStyle;
		ctx.lineWidth = lineWidth;
		ctx.lineCap = "round";
		ctx.beginPath();
		ctx.moveTo(a.x + ux * 4, a.y + uy * 4);
		ctx.lineTo(b.x - ux * head * .7, b.y - uy * head * .7);
		ctx.stroke();
		ctx.beginPath();
		ctx.moveTo(b.x, b.y);
		ctx.lineTo(b.x - ux * head + -uy * head * .55, b.y - uy * head + ux * head * .55);
		ctx.lineTo(b.x - ux * head - -uy * head * .55, b.y - uy * head - ux * head * .55);
		ctx.closePath();
		ctx.fill();
		ctx.beginPath();
		ctx.arc(a.x, a.y, lineWidth, 0, Math.PI * 2);
		ctx.fill();
		ctx.restore();
	};
	opts.arrows.forEach((arrow, index) => {
		if (arrow.via) {
			segment(arrow.from, arrow.via, arrow, index);
			segment(arrow.via, arrow.to, arrow, index);
		} else segment(arrow.from, arrow.to, arrow, index);
	});
	if (opts.choice) {
		const token = (sq, label, fill, ink) => {
			const [vr, vc] = toViewSquare(sq, opts.flip);
			const x = coord + vc * cell;
			const y = coord + vr * cell;
			ctx.save();
			ctx.globalAlpha = 1;
			ctx.fillStyle = fill;
			ctx.strokeStyle = "#2f5d50";
			ctx.lineWidth = Math.max(1, cell * .08);
			ctx.fillRect(x + 1, y + 1, cell - 2, cell - 2);
			ctx.strokeRect(x + 1, y + 1, cell - 2, cell - 2);
			ctx.fillStyle = ink;
			ctx.font = `bold ${Math.max(9, cell * .55)}px sans-serif`;
			ctx.textAlign = "center";
			ctx.textBaseline = "middle";
			ctx.fillText(label, x + cell / 2, y + cell / 2);
			ctx.restore();
		};
		token(opts.choice.target, "+", "#2f5d50", "#f4f0e6");
		if (opts.choice.decline) token(opts.choice.decline, "=", "#f4f0e6", "#2f5d50");
	}
}
// src/ui/controller.ts
/**
* Input controller.
*
* Translates mouse events on the canvas into game actions, triggers
* re-renders when the game state changes, and offers a modal dialog when
* one destination square has several legal moves (promotion / igui).
*/
var Controller = class {
	canvas;
	ctx;
	overlay;
	overlayCtx;
	state;
	hoverSq = null;
	rafId = 0;
	dragFrom = null;
	dragOrigin = null;
	dragPx = null;
	dragPointerId = null;
	dragActive = false;
	suppressClick = false;
	/** Touch requires a deliberate long-press so ordinary swipes still scroll. */
	dragArmTimer = 0;
	touchDrag = window.matchMedia("(pointer: coarse)").matches;
	constructor(canvas, ctx, state, overlay = null) {
		this.canvas = canvas;
		this.ctx = ctx;
		this.overlay = overlay;
		this.overlayCtx = overlay?.getContext("2d") ?? null;
		this.state = state;
		this.bindEvents();
		state.subscribe(() => {
			this.canvas.dataset["drag"] = String(this.state.settings.dragMove);
			this.scheduleDraw();
		});
		this.canvas.dataset["drag"] = String(this.state.settings.dragMove);
	}
	/** Convert a canvas-relative pixel coordinate to a board (row, col). */
	pixelToSquare(px, py) {
		const { cell, coord } = layoutFor(this.state.settings.zoom);
		const vc = Math.floor((px - coord) / cell);
		const vr = Math.floor((py - coord) / cell);
		if (vr < 0 || vr >= 36 || vc < 0 || vc >= 36) return null;
		return fromViewSquare([vr, vc], this.state.settings.flip);
	}
	/** Get mouse position in logical board pixels, independent of DPR/CSS scale. */
	mousePos(e) {
		const rect = this.canvas.getBoundingClientRect();
		const { width } = layoutFor(this.state.settings.zoom);
		const sx = rect.width > 0 ? width / rect.width : 1;
		const sy = rect.height > 0 ? width / rect.height : 1;
		return {
			px: (e.clientX - rect.left) * sx,
			py: (e.clientY - rect.top) * sy
		};
	}
	bindEvents() {
		this.canvas.addEventListener("mousemove", (e) => this.onMouseMove(e));
		this.canvas.addEventListener("mouseleave", () => this.onMouseLeave());
		this.canvas.addEventListener("click", (e) => this.onClick(e));
		this.canvas.addEventListener("pointerdown", (e) => this.onPointerDown(e));
		this.canvas.addEventListener("pointermove", (e) => this.onPointerMove(e));
		this.canvas.addEventListener("touchmove", (e) => {
			if (this.dragActive) e.preventDefault();
		}, { passive: false });
		this.canvas.addEventListener("pointerup", (e) => void this.onPointerUp(e));
		this.canvas.addEventListener("pointercancel", () => this.clearDrag());
		this.canvas.addEventListener("lostpointercapture", () => this.clearDrag());
		this.canvas.addEventListener("keydown", (e) => this.onKeyDown(e));
		window.addEventListener("resize", () => this.scheduleDraw());
	}
	/** Movement threshold before a mouse press becomes a drag. Touch uses a
	*  long-press instead so ordinary swipes keep scrolling the board. */
	dragThreshold() {
		return 4;
	}
	onPointerDown(e) {
		if (!this.state.settings.dragMove || e.button !== 0 || this.state.promotionChoice) return;
		const board = this.state.board;
		if (!board || board.game_over || this.state.busy) return;
		const { px, py } = this.mousePos(e);
		const sq = this.pixelToSquare(px, py);
		if (!sq) return;
		const piece = board.board[sq[0]]?.[sq[1]] ?? null;
		if (!piece || piece.color !== board.side_to_move) return;
		this.dragFrom = sq;
		this.dragOrigin = {
			x: e.clientX,
			y: e.clientY
		};
		this.dragPointerId = e.pointerId;
		if (this.touchDrag && e.pointerType === "touch") this.dragArmTimer = window.setTimeout(() => {
			this.armDrag();
		}, 500);
		else this.canvas.setPointerCapture(e.pointerId);
	}
	/** Flip a pending press into an active drag (called by timer or movement). */
	armDrag() {
		if (!this.dragFrom || this.dragActive) return;
		this.dragActive = true;
		const [r, c] = this.dragFrom;
		this.state.select(r, c);
		this.state.inspect(r, c);
		if (this.dragPointerId !== null && !this.canvas.hasPointerCapture(this.dragPointerId)) this.canvas.setPointerCapture(this.dragPointerId);
	}
	onPointerMove(e) {
		if (!this.dragFrom || e.pointerId !== this.dragPointerId) return;
		const origin = this.dragOrigin;
		if (!origin) return;
		const travelled = Math.hypot(e.clientX - origin.x, e.clientY - origin.y);
		if (!this.dragActive) {
			if (this.touchDrag && e.pointerType === "touch") {
				if (travelled > this.dragThreshold()) this.cancelArm();
				return;
			}
			if (travelled > this.dragThreshold()) this.armDrag();
		}
		if (!this.dragActive) return;
		const { px, py } = this.mousePos(e);
		this.dragPx = {
			px,
			py
		};
		this.hoverSq = this.pixelToSquare(px, py);
		this.canvas.style.cursor = "grabbing";
		this.scheduleDraw();
	}
	/** Cancel a pending (not yet active) drag without clearing a live one. */
	cancelArm() {
		if (this.dragArmTimer) {
			window.clearTimeout(this.dragArmTimer);
			this.dragArmTimer = 0;
		}
		this.dragFrom = null;
		this.dragOrigin = null;
		this.dragPointerId = null;
	}
	async onPointerUp(e) {
		if (!this.dragFrom || e.pointerId !== this.dragPointerId) return;
		const from = this.dragFrom;
		const active = this.dragActive;
		const { px, py } = this.mousePos(e);
		const target = this.pixelToSquare(px, py);
		this.clearDrag();
		if (!active) return;
		this.suppressClick = true;
		this.state.cursor = target ?? from;
		if (!target || target[0] === from[0] && target[1] === from[1]) return;
		await this.state.select(from[0], from[1]);
		const matches = this.state.legalMoves.filter((m) => m.to[0] === target[0] && m.to[1] === target[1]);
		if (matches.length) await this.handleTarget(matches);
		else this.state.clearSelection();
	}
	clearDrag() {
		if (this.dragArmTimer) {
			window.clearTimeout(this.dragArmTimer);
			this.dragArmTimer = 0;
		}
		if (this.dragPointerId !== null && this.canvas.hasPointerCapture(this.dragPointerId)) this.canvas.releasePointerCapture(this.dragPointerId);
		this.dragFrom = null;
		this.dragOrigin = null;
		this.dragPx = null;
		this.dragPointerId = null;
		this.dragActive = false;
		this.hoverSq = null;
		this.canvas.style.cursor = "default";
		this.scheduleDraw();
	}
	/** Arrow keys move a visible board cursor; Enter/Space activates it. */
	onKeyDown(e) {
		if (e.ctrlKey || e.metaKey || e.altKey || e.defaultPrevented) return;
		const rawDelta = {
			ArrowUp: [-1, 0],
			ArrowDown: [1, 0],
			ArrowLeft: [0, -1],
			ArrowRight: [0, 1]
		}[e.key];
		if (rawDelta) {
			const delta = this.state.settings.flip ? [-rawDelta[0], -rawDelta[1]] : rawDelta;
			const next = this.state.cursor[0] + delta[0];
			const col = this.state.cursor[1] + delta[1];
			if (next < 0 || next > 35 || col < 0 || col > 35) return;
			e.preventDefault();
			this.state.moveCursor(delta[0], delta[1]);
			return;
		}
		if (e.key === "Enter" || e.key === " ") {
			e.preventDefault();
			this.activateSquare(this.state.cursor);
		}
	}
	onMouseMove(e) {
		const { px, py } = this.mousePos(e);
		const sq = this.pixelToSquare(px, py);
		if (sq) {
			if (!this.hoverSq || this.hoverSq[0] !== sq[0] || this.hoverSq[1] !== sq[1]) {
				this.hoverSq = sq;
				this.canvas.style.cursor = this.cursorFor(sq);
				this.scheduleDraw();
			}
		} else if (this.hoverSq) {
			this.hoverSq = null;
			this.canvas.style.cursor = "default";
			this.scheduleDraw();
		}
	}
	cursorFor([r, c]) {
		const board = this.state.board;
		if (!board) return "default";
		if (this.state.selectedSq) {
			if (this.state.legalMoves.some((m) => m.to[0] === r && m.to[1] === c)) return "pointer";
		}
		const cell = board.board[r]?.[c];
		if (this.state.settings.dragMove && cell && cell.color === board.side_to_move && !board.game_over) return "grab";
		return cell ? "pointer" : "default";
	}
	onMouseLeave() {
		if (this.hoverSq) {
			this.hoverSq = null;
			this.scheduleDraw();
		}
	}
	async onClick(e) {
		if (this.suppressClick) {
			this.suppressClick = false;
			return;
		}
		const { px, py } = this.mousePos(e);
		const sq = this.pixelToSquare(px, py);
		if (!sq) return;
		this.state.cursor = sq;
		await this.activateSquare(sq);
	}
	/** Select / move / inspect at `sq` — shared by pointer and keyboard. */
	async activateSquare(sq) {
		const [r, c] = sq;
		const board = this.state.board;
		if (!board) return;
		const choice = this.state.promotionChoice;
		if (choice) {
			if (r === choice.target[0] && c === choice.target[1]) {
				const promoted = choice.promoted[0];
				this.state.setPromotionChoice(null);
				if (promoted) await this.playChoice(promoted);
				return;
			}
			if (choice.decline && r === choice.decline[0] && c === choice.decline[1]) {
				const plain = choice.plain[0];
				this.state.setPromotionChoice(null);
				if (plain) await this.playChoice(plain);
				return;
			}
			this.state.setPromotionChoice(null);
		}
		if (this.state.selectedSq) {
			const matches = this.state.legalMoves.filter((m) => m.to[0] === r && m.to[1] === c);
			if (matches.length > 0) {
				await this.handleTarget(matches);
				return;
			}
			const clicked = board.board[r]?.[c] ?? null;
			if (clicked && clicked.color === board.side_to_move && !board.game_over) {
				this.state.clearSelection();
				await this.state.select(r, c);
				this.state.inspect(r, c);
				return;
			}
			this.state.clearSelection();
			if (clicked) this.state.inspect(r, c);
			else this.state.clearInspection();
			return;
		}
		const cell = board.board[r]?.[c] ?? null;
		if (!cell) {
			this.state.clearInspection();
			return;
		}
		if (cell.color === board.side_to_move && !board.game_over) await this.state.select(r, c);
		this.state.inspect(r, c);
	}
	/** Find a nearby empty square for the "stay unpromoted" token. */
	findDeclineSquare(target, board) {
		for (let distance = 1; distance <= 6; distance++) for (let dr = -distance; dr <= distance; dr++) for (const dc of [-distance, distance]) {
			const candidates = [[target[0] + dr, target[1] + dc], [target[0] + dc, target[1] + dr]];
			for (const candidate of candidates) {
				const r = candidate[0];
				const c = candidate[1];
				if (r === void 0 || c === void 0) continue;
				if (r < 0 || r >= 36 || c < 0 || c >= 36) continue;
				if (board.board[r]?.[c]) continue;
				if (r === target[0] && c === target[1]) continue;
				if (this.state.selectedSq?.[0] === r && this.state.selectedSq?.[1] === c) continue;
				return [r, c];
			}
		}
		return null;
	}
	/** Apply one of the on-board promotion choices. */
	async playChoice(m) {
		const selected = this.state.selectedSq;
		if (!selected) return;
		await this.state.play(selected[0], selected[1], m.to[0], m.to[1], m.promotion, m.mid_sq ?? null);
		this.state.clearSelection();
	}
	/** Apply a move—asking the user only when several moves are possible. */
	async handleTarget(matches) {
		const board = this.state.board;
		if (!board || !this.state.selectedSq) return;
		const [fr, fc] = this.state.selectedSq;
		let target = matches[0] ?? null;
		if (matches.length > 1) {
			const promoted = matches.filter((m) => m.promotion);
			const plain = matches.filter((m) => !m.promotion);
			const first = matches[0];
			if (first && promoted.length === 1 && plain.length === 1) {
				const firstTo = first.to;
				const targetSq = [firstTo[0], firstTo[1]];
				this.state.setPromotionChoice({
					target: targetSq,
					promoted,
					plain,
					decline: this.findDeclineSquare(targetSq, board)
				});
				return;
			}
			const choices = matches.map((m, i) => ({
				label: describeMove(m, i),
				detail: [
					m.promotion ? "promotes" : null,
					m.is_igui ? "igui (capture in place)" : null,
					m.captured ? `captures ${m.captured}` : null,
					m.mid_sq != null ? `mid_sq=${m.mid_sq}` : null
				].filter(Boolean).join(" · "),
				value: m
			}));
			target = await openChoiceModal("Choose a move", `${matches.length} legal moves reach this square.`, choices);
		}
		if (!target) return;
		await this.state.play(fr, fc, target.to[0], target.to[1], target.promotion, target.mid_sq ?? null);
	}
	scheduleDraw() {
		if (this.rafId) return;
		this.rafId = requestAnimationFrame(() => {
			this.rafId = 0;
			this.draw();
		});
	}
	draw() {
		const board = this.state.board;
		if (!board) return;
		const { width } = layoutFor(this.state.settings.zoom);
		const dpr = Math.max(1, Math.min(3, window.devicePixelRatio || 1));
		const backing = Math.round(width * dpr);
		if (this.canvas.width !== backing || this.canvas.height !== backing) {
			this.canvas.width = backing;
			this.canvas.height = backing;
		}
		if (this.canvas.style.width !== `${width}px`) this.canvas.style.width = `${width}px`;
		if (this.canvas.style.height !== `${width}px`) this.canvas.style.height = `${width}px`;
		this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
		render(this.ctx, {
			state: board,
			selectedSq: this.state.selectedSq,
			inspectSq: this.state.inspection?.square ?? null,
			legalMoves: this.state.legalMoves,
			hoverSq: this.hoverSq,
			lastFrom: this.state.lastMoveFrom,
			lastTo: this.state.lastMoveTo,
			useKanji: this.state.settings.useKanji,
			flip: this.state.settings.flip,
			zoom: this.state.settings.zoom,
			showLegal: this.state.settings.showLegal,
			showCoords: this.state.settings.showCoords,
			cursor: this.state.cursor,
			theme: this.state.activeTheme
		});
		if (this.dragActive && this.dragFrom && this.dragPx) {
			const piece = board.board[this.dragFrom[0]]?.[this.dragFrom[1]];
			if (piece) {
				const theme = this.state.activeTheme;
				const abbrev = piece.piece;
				const promoted = abbrev.startsWith("+");
				const symbol = this.state.settings.useKanji ? pieceKanji(promoted ? abbrev.slice(1) : abbrev) : abbrev;
				const { cell } = layoutFor(this.state.settings.zoom);
				this.ctx.save();
				this.ctx.globalAlpha = .85;
				drawToken(this.ctx, this.dragPx.px - cell / 2, this.dragPx.py - cell / 2, cell, piece.color, promoted, symbol, theme.pieceStyle, theme.colors);
				this.ctx.restore();
			}
		}
		if (!this.overlay || !this.overlayCtx) return;
		if (this.overlay.width !== backing || this.overlay.height !== backing) {
			this.overlay.width = backing;
			this.overlay.height = backing;
		}
		if (this.overlay.style.width !== `${width}px`) this.overlay.style.width = `${width}px`;
		if (this.overlay.style.height !== `${width}px`) this.overlay.style.height = `${width}px`;
		this.overlayCtx.setTransform(dpr, 0, 0, dpr, 0, 0);
		renderOverlay(this.overlayCtx, {
			arrows: this.state.analysisArrows,
			flip: this.state.settings.flip,
			zoom: this.state.settings.zoom,
			choice: this.state.promotionChoice
		});
	}
};
function describeMove(m, index) {
	const dest = `(${m.to[0]}, ${m.to[1]})`;
	const suffix = m.promotion ? " +" : "";
	return `${index + 1}. Move to ${dest}${suffix}`;
}
// src/ui/telemetry.ts
/** Human-readable one-line summary of the most recent search. */
function describeSearch(s) {
	const nps = Math.round(s.nodes / Math.max(1, s.time_ms) * 1e3).toLocaleString();
	return `d${s.depth} score ${s.score} · ${s.nodes.toLocaleString()} nodes / ${s.time_ms} ms · ${nps} nps · TT ${(s.hashfull / 10).toFixed(1)}%`;
}
/** Normalised series in [-1, 1] for drawing: score, nps and TT occupancy. */
function telemetrySeries(history) {
	if (history.length === 0) return [
		[],
		[],
		[]
	];
	const maxScore = Math.max(1, ...history.map((s) => Math.abs(s.score)));
	const maxNps = Math.max(1, ...history.map((s) => s.nodes / Math.max(1, s.time_ms)));
	return [
		history.map((s) => s.score / maxScore),
		history.map((s) => s.nodes / Math.max(1, s.time_ms) / maxNps),
		history.map((s) => s.hashfull / 1e3)
	];
}
// \0vite/preload-helper.js
var scriptRel = "modulepreload";
var assetsURL = function(dep, importerUrl) {
	return new URL(dep, importerUrl).href;
};
var seen = {};
var isCssPreloadUrl = function isCssPreloadUrl(url) {
	return url.pathname.endsWith(".css");
};
var preloadOnce = function preloadOnce(seen, href, preload) {
	if (href in seen) return seen[href];
	const promise = preload();
	if (!promise) {
		seen[href] = void 0;
		return;
	}
	const preloadPromise = promise.then(() => {
		seen[href] = void 0;
	}, (err) => {
		seen[href] = void 0;
		throw err;
	});
	seen[href] = preloadPromise;
	return preloadPromise;
};
var __vitePreload = function preload(baseModule, deps, importerUrl) {
	let promise = Promise.resolve();
	if (deps && deps.length > 0) {
		let preloadedHrefs;
		const cspNonceMeta = document.querySelector("meta[property=csp-nonce]");
		const cspNonce = cspNonceMeta?.nonce || cspNonceMeta?.getAttribute("nonce");
		function allSettled(promises) {
			return Promise.all(promises.map((p) => Promise.resolve(p).then((value) => ({
				status: "fulfilled",
				value
			}), (reason) => ({
				status: "rejected",
				reason
			}))));
		}
		function importMetaResolve(specifier) {
			if (import.meta.resolve) return new URL(import.meta.resolve(specifier));
			return new URL(
				specifier,
				/** #__KEEP__ */
				import.meta.url
			);
		}
		promise = allSettled(deps.map((depString) => {
			depString = assetsURL(depString, importerUrl);
			const dep = importMetaResolve(depString);
			const isCss = isCssPreloadUrl(dep);
			return preloadOnce(seen, dep.href, () => {
				if (preloadedHrefs === void 0) {
					preloadedHrefs = {
						all: /* @__PURE__ */ new Set(),
						styles: /* @__PURE__ */ new Set()
					};
					const links = document.getElementsByTagName("link");
					for (let i = links.length - 1; i >= 0; i--) {
						const link = links[i];
						preloadedHrefs.all.add(link.href);
						if (link.rel === "stylesheet") preloadedHrefs.styles.add(link.href);
					}
				}
				if ((isCss ? preloadedHrefs.styles : preloadedHrefs.all).has(dep.href)) return;
				const link = document.createElement("link");
				link.rel = isCss ? "stylesheet" : scriptRel;
				if (!isCss) link.as = "script";
				link.crossOrigin = "";
				link.href = dep.href;
				if (cspNonce) link.setAttribute("nonce", cspNonce);
				document.head.appendChild(link);
				if (isCss) return new Promise((res, rej) => {
					const handleSettle = (e) => {
						link.removeEventListener("load", handleSettle);
						link.removeEventListener("error", handleSettle);
						if (e.type === "error") rej(/* @__PURE__ */ new Error(`Unable to preload CSS for ${dep}`));
						else res(e);
					};
					link.addEventListener("load", handleSettle);
					link.addEventListener("error", handleSettle);
				});
			});
		}).filter((p) => p !== void 0));
	}
	function handlePreloadError(err) {
		const e = new Event("vite:preloadError", { cancelable: true });
		e.payload = err;
		window.dispatchEvent(e);
		if (!e.defaultPrevented) throw err;
	}
	return promise.then((res) => {
		for (const item of res || []) {
			if (item.status !== "rejected") continue;
			handlePreloadError(item.reason);
		}
		return baseModule().catch(handlePreloadError);
	});
};
// src/ui/diagnostics.ts
function setupDiagnostics(state, $) {
	const devPanel = document.querySelector(".dev-tools");
	let devVisible = false;
	function toggleDevTools() {
		if (!devPanel) return;
		devVisible = !devVisible;
		devPanel.hidden = !devVisible;
		state.announce(devVisible ? "Developer tools shown" : "Developer tools hidden", "info");
		if (devVisible) refreshDiagnostics();
	}
	let logFilter = "info";
	let autoRefresh = false;
	let autoTimer = null;
	let lastLogs = null;
	/** Draw nps / score / hashfull over the last searches on a canvas. */
	function drawSearchChart() {
		const canvas = document.getElementById("dev-search-chart");
		const out = document.getElementById("dev-search-stats");
		if (!canvas) return;
		const ctx = canvas.getContext("2d");
		if (!ctx) return;
		const { width: w, height: h } = canvas;
		ctx.clearRect(0, 0, w, h);
		const history = state.searchHistory;
		const last = history.at(-1);
		if (out) out.textContent = last ? `${history.length} searches · last ${describeSearch(last)}` : "No searches yet";
		if (history.length < 2) return;
		const colors = [
			"#38bdf8",
			"#4ade80",
			"#fbbf24"
		];
		const series = telemetrySeries(history);
		ctx.lineWidth = 1.5;
		series.forEach((values, s) => {
			ctx.strokeStyle = colors[s] ?? "#38bdf8";
			ctx.beginPath();
			values.forEach((v, i) => {
				const x = i / Math.max(1, values.length - 1) * (w - 4) + 2;
				const y = h - 3 - (v + 1) / 2 * (h - 6);
				if (i === 0) ctx.moveTo(x, y);
				else ctx.lineTo(x, y);
			});
			ctx.stroke();
		});
		ctx.fillStyle = "#64748b";
		ctx.font = "8px sans-serif";
		ctx.fillText("score", 4, 10);
		ctx.fillText("nps", 40, 10);
		ctx.fillText("TT", 68, 10);
	}
	/** Render the cached logs with the active level filter. */
	function renderLogs() {
		const el = document.getElementById("dev-logs");
		if (!el || !lastLogs) return;
		const rank = {
			error: 3,
			warn: 2,
			info: 1,
			debug: 0
		};
		const shown = lastLogs.entries.filter((e) => rank[e.level] >= rank[logFilter]);
		el.textContent = shown.length ? shown.map((e) => `${new Date(e.ts_ms).toLocaleTimeString()} ${e.level.toUpperCase().padEnd(5)} [${e.request_id}] ${e.target}: ${e.message}`).join("\n") : `No ${logFilter}+ entries (${lastLogs.total} buffered)`;
	}
	state.subscribe(() => {
		if (devVisible) drawSearchChart();
	});
	/** Load the server's public config and the most recent structured logs. */
	async function refreshDiagnostics() {
		const configEl = document.getElementById("dev-config");
		try {
			const [config, logs, gpu] = await Promise.all([
				fetchConfig(),
				fetchLogs(50),
				fetchGpu()
			]);
			const gpuEl = document.getElementById("dev-gpu");
			if (gpuEl) {
				gpuEl.textContent = gpu.detect_enabled ? `GPU: ${gpu.adapters.length} adapter(s) · ${gpu.adapters.map((a) => `${a.name} (${a.backend})`).join(", ") || "none"}` : "GPU: detection off — rebuild with --features gpu-detect";
				gpuEl.title = gpu.report;
			}
			if (configEl) configEl.textContent = `v${config.version} · ${config.sessions ? "sessions" : "shared"} (${config.anon_policy}) · body ≤ ${(config.max_body_bytes / 1024).toFixed(0)} KiB · search ≤ ${config.max_concurrent_searches} · log ring ${config.log_capacity}${config.log_file_enabled ? " + file" : ""}`;
			lastLogs = logs;
			renderLogs();
			drawSearchChart();
		} catch (err) {
			const message = err instanceof Error ? err.message : String(err);
			const el = document.getElementById("dev-logs");
			if (el) el.textContent = `Diagnostics unavailable: ${message}`;
		}
	}
	function toolOutput(text) {
		const el = document.getElementById("engine-tool-output");
		if (el) el.textContent = text;
	}
	$("btn-perft").addEventListener("click", async () => {
		const depth = Number($("perft-depth").value) || 2;
		toolOutput("Running perft…");
		try {
			const result = await fetchPerft(depth);
			toolOutput(`perft(${result.depth}) = ${result.nodes.toLocaleString()} nodes in ${result.time_ms} ms`);
		} catch (err) {
			toolOutput(`Perft failed: ${err instanceof Error ? err.message : String(err)}`);
		}
	});
	$("btn-analyze-depth").addEventListener("click", async () => {
		const depth = Math.min(12, Number($("analyze-depth").value) || 2);
		toolOutput("Analyzing…");
		try {
			const result = await analyze(depth);
			toolOutput(`d${result.depth}: score ${result.score} · ${result.nodes.toLocaleString()} nodes · ${result.time_ms} ms`);
			state.init();
		} catch (err) {
			toolOutput(`Analysis failed: ${err instanceof Error ? err.message : String(err)}`);
		}
	});
	$("wasm-net").addEventListener("change", async (event) => {
		const file = event.target.files?.[0];
		if (!file) return;
		try {
			const { wasmLoadNetwork } = await __vitePreload(async () => {
				const { wasmLoadNetwork } = await import("./wasm-d090g_jp.js");
				return { wasmLoadNetwork };
			}, [], import.meta.url);
			await wasmLoadNetwork(new Uint8Array(await file.arrayBuffer()));
			state.announce(`NNUE loaded in WASM: ${file.name}`, "success");
			state.init();
		} catch (err) {
			state.announce(`NNUE load failed: ${err instanceof Error ? err.message : String(err)}`, "error");
		}
	});
	$("btn-refresh-eval").addEventListener("click", async () => {
		try {
			const info = await fetchEval();
			toolOutput(`Eval ${info.eval_score} · material ${info.material_score} · ${info.black_pieces}/${info.white_pieces} pieces`);
		} catch (err) {
			toolOutput(`Eval failed: ${err instanceof Error ? err.message : String(err)}`);
		}
	});
	$("btn-refresh-diag").addEventListener("click", () => {
		toolOutput("Refreshing config, GPU and logs…");
		refreshDiagnostics().then(() => toolOutput("Diagnostics refreshed."));
	});
	/** Map each dev button to the make/Cargo target it runs. */
	const devTargets = {
		"dev-nnue-pack": "make nnue-pack   (zstd-compress nets/tk.tkn + sha256)",
		"dev-nnue-parity": "make nnue-parity   (dump positions + parity_gate.py)",
		"dev-version-race": "make version-race   (play current vs older commit)",
		"dev-strength": "make strength   (Elo ladder vs depth d-1)",
		"dev-coverage": "make coverage   (dataset coverage analyzer)",
		"dev-calibration": "make calibration   (bucket calibration analyzer)"
	};
	document.getElementById("dev-refresh-logs")?.addEventListener("click", () => void refreshDiagnostics());
	document.getElementById("dev-export-logs")?.addEventListener("click", () => {
		const blob = new Blob([JSON.stringify(lastLogs, null, 2)], { type: "application/json" });
		const a = document.createElement("a");
		a.href = URL.createObjectURL(blob);
		a.download = `taikyoku-logs-${Date.now()}.json`;
		a.click();
		URL.revokeObjectURL(a.href);
		state.announce("Logs exported", "success");
	});
	document.getElementById("dev-toggle-auto")?.addEventListener("click", (event) => {
		autoRefresh = !autoRefresh;
		const btn = event.currentTarget;
		btn.textContent = `Auto: ${autoRefresh ? "on" : "off"}`;
		btn.setAttribute("aria-pressed", String(autoRefresh));
		if (autoRefresh) autoTimer = window.setInterval(() => void refreshDiagnostics(), 5e3);
		else if (autoTimer !== null) {
			window.clearInterval(autoTimer);
			autoTimer = null;
		}
	});
	document.querySelectorAll(".dev-filter button").forEach((btn) => {
		btn.addEventListener("click", () => {
			logFilter = btn.dataset["level"];
			document.querySelectorAll(".dev-filter button").forEach((b) => {
				b.setAttribute("aria-pressed", "false");
			});
			btn.setAttribute("aria-pressed", "true");
			renderLogs();
		});
	});
	document.getElementById("dev-copy-config")?.addEventListener("click", () => {
		fetchConfig().then((cfg) => {
			navigator.clipboard.writeText(JSON.stringify(cfg, null, 2)).then(() => {
				state.announce("Server config copied", "success");
			});
		});
	});
	Object.entries(devTargets).forEach(([id, cmd]) => {
		const btn = document.getElementById(id);
		if (!btn) return;
		btn.addEventListener("click", () => {
			navigator.clipboard.writeText(cmd).then(() => {
				state.announce(`Copied: ${cmd}`, "success");
			});
		});
	});
	return { toggleDevTools };
}
// src/ui/movementDiagram.ts
/** Engine direction constants → screen deltas (x right, y down). */
var DIR_VECTORS = [
	[0, -1],
	[1, -1],
	[1, 0],
	[1, 1],
	[0, 1],
	[-1, 1],
	[-1, 0],
	[-1, -1]
];
var SVG_NS = "http://www.w3.org/2000/svg";
/** Unique marker ids: several diagrams can live on one page at once. */
var diagramSeq = 0;
/** Normalise the engine's slide list (it can repeat a direction). */
function movementPatternFrom(piece) {
	const byDir = /* @__PURE__ */ new Map();
	for (const [dir, range] of piece.slides ?? []) {
		if (!Number.isInteger(dir) || dir < 0 || dir > 7) continue;
		const next = Math.max(range, 0);
		const current = byDir.get(dir);
		if (current === void 0 || next === 0) byDir.set(dir, next);
		else if (current !== 0) byDir.set(dir, Math.max(current, next));
	}
	return {
		slides: [...byDir.entries()].sort((a, b) => a[0] - b[0]),
		jumps: (piece.jumps ?? []).filter(([dr, dc]) => Number.isFinite(dr) && Number.isFinite(dc) && (dr !== 0 || dc !== 0)),
		hook: piece.hook ?? null,
		area: piece.area ?? 0,
		rangeCapture: [...new Set(piece.range_capture ?? [])].filter((d) => d >= 0 && d <= 7).sort(),
		igui: piece.has_igui
	};
}
/** Number of squares from the centre that the diagram must cover. */
function diagramRadius(pattern, cap = 5) {
	let radius = 1;
	for (const [, range] of pattern.slides) radius = Math.max(radius, range === 0 ? cap : Math.min(range, cap));
	for (const [dr, dc] of pattern.jumps) radius = Math.max(radius, Math.min(cap, Math.max(Math.abs(dr), Math.abs(dc))));
	if (pattern.area > 0) radius = Math.max(radius, Math.min(cap, pattern.area));
	if (pattern.hook) radius = Math.max(radius, 2);
	return Math.max(1, Math.min(cap, radius));
}
/** Short human-readable summary used as the diagram's accessible name. */
function describeMovement(pattern) {
	const parts = [];
	const steps = pattern.slides.filter(([, range]) => range === 1).length;
	const slides = pattern.slides.length - steps;
	const jumpCount = pattern.jumps.length;
	if (steps) parts.push(`${steps} ${steps === 1 ? "step" : "steps"}`);
	if (slides) parts.push(`${slides} slide ${slides === 1 ? "direction" : "directions"}`);
	if (jumpCount) parts.push(`${jumpCount} ${jumpCount === 1 ? "jump" : "jumps"}`);
	if (pattern.rangeCapture.length) parts.push("range capture");
	if (pattern.hook) parts.push(`${pattern.hook} hook`);
	if (pattern.area > 0) parts.push(`area ×${pattern.area}`);
	if (pattern.igui) parts.push("igui");
	return parts.length ? parts.join(" · ") : "no movement";
}
/**
* Build the diagram for a piece. Returns a wrapper with the SVG plus a short
* symbol legend, so callers only have to append one node.
*/
function createMovementDiagram(piece, glyph) {
	const pattern = movementPatternFrom(piece);
	const radius = diagramRadius(pattern);
	const cell = 22;
	const size = cell * (radius * 2 + 1);
	const center = (radius + .5) * cell;
	const wrap = document.createElement("div");
	wrap.className = "movement-diagram";
	const svg = document.createElementNS(SVG_NS, "svg");
	svg.setAttribute("viewBox", `0 0 ${size} ${size}`);
	svg.setAttribute("role", "img");
	svg.setAttribute("aria-label", `${piece.name}: ${describeMovement(pattern)}`);
	svg.classList.add("movement-diagram-svg");
	const title = document.createElementNS(SVG_NS, "title");
	title.textContent = `${piece.name}: ${describeMovement(pattern)}`;
	svg.appendChild(title);
	const arrowId = `md-arrow-${++diagramSeq}`;
	const captureArrowId = `md-arrow-capture-${diagramSeq}`;
	const defs = document.createElementNS(SVG_NS, "defs");
	for (const [id, className] of [[arrowId, "md-arrow-normal"], [captureArrowId, "md-arrow-capture"]]) {
		const marker = document.createElementNS(SVG_NS, "marker");
		marker.setAttribute("id", id);
		marker.setAttribute("viewBox", "0 0 8 8");
		marker.setAttribute("refX", "7");
		marker.setAttribute("refY", "4");
		marker.setAttribute("markerWidth", "5");
		marker.setAttribute("markerHeight", "5");
		marker.setAttribute("orient", "auto-start-reverse");
		const path = document.createElementNS(SVG_NS, "path");
		path.setAttribute("d", "M0,0 L8,4 L0,8 z");
		path.classList.add(className);
		marker.appendChild(path);
		defs.appendChild(marker);
	}
	svg.appendChild(defs);
	const board = document.createElementNS(SVG_NS, "rect");
	board.setAttribute("x", "0.5");
	board.setAttribute("y", "0.5");
	board.setAttribute("width", String(size - 1));
	board.setAttribute("height", String(size - 1));
	board.setAttribute("rx", "4");
	board.classList.add("md-board");
	svg.appendChild(board);
	for (let i = 1; i < radius * 2 + 1; i++) {
		const offset = i * cell;
		const vertical = document.createElementNS(SVG_NS, "line");
		vertical.setAttribute("x1", String(offset));
		vertical.setAttribute("x2", String(offset));
		vertical.setAttribute("y1", "0");
		vertical.setAttribute("y2", String(size));
		vertical.classList.add("md-grid");
		svg.appendChild(vertical);
		const horizontal = document.createElementNS(SVG_NS, "line");
		horizontal.setAttribute("x1", "0");
		horizontal.setAttribute("x2", String(size));
		horizontal.setAttribute("y1", String(offset));
		horizontal.setAttribute("y2", String(offset));
		horizontal.classList.add("md-grid");
		svg.appendChild(horizontal);
	}
	const point = (dx, dy) => [center + dx * cell, center + dy * cell];
	for (const dir of pattern.rangeCapture) {
		const vector = DIR_VECTORS[dir];
		if (!vector) continue;
		const [ux, uy] = vector;
		const [x2, y2] = point(ux * radius, uy * radius);
		const line = document.createElementNS(SVG_NS, "line");
		line.setAttribute("x1", String(center));
		line.setAttribute("y1", String(center));
		line.setAttribute("x2", String(x2));
		line.setAttribute("y2", String(y2));
		line.setAttribute("marker-end", `url(#${captureArrowId})`);
		line.classList.add("md-capture");
		svg.appendChild(line);
	}
	for (const [dir, range] of pattern.slides) {
		const vector = DIR_VECTORS[dir];
		if (!vector) continue;
		const [ux, uy] = vector;
		const steps = range === 0 ? radius : Math.min(range, radius);
		if (steps <= 0) continue;
		const [x2, y2] = point(ux * steps, uy * steps);
		if (steps === 1) {
			const dot = document.createElementNS(SVG_NS, "circle");
			dot.setAttribute("cx", String(x2));
			dot.setAttribute("cy", String(y2));
			dot.setAttribute("r", "4");
			dot.classList.add("md-step");
			svg.appendChild(dot);
			continue;
		}
		const line = document.createElementNS(SVG_NS, "line");
		line.setAttribute("x1", String(center));
		line.setAttribute("y1", String(center));
		line.setAttribute("x2", String(x2));
		line.setAttribute("y2", String(y2));
		if (range === 0 || range > radius) {
			line.setAttribute("marker-end", `url(#${arrowId})`);
			line.classList.add("md-unlimited");
		} else {
			const end = document.createElementNS(SVG_NS, "circle");
			end.setAttribute("cx", String(x2));
			end.setAttribute("cy", String(y2));
			end.setAttribute("r", "2.5");
			end.classList.add("md-range-end");
			svg.appendChild(end);
		}
		line.classList.add("md-slide");
		svg.appendChild(line);
	}
	for (const [dr, dc] of pattern.jumps) {
		const [x, y] = point(dc, dr);
		const star = document.createElementNS(SVG_NS, "text");
		star.setAttribute("x", String(x));
		star.setAttribute("y", String(y));
		star.setAttribute("text-anchor", "middle");
		star.setAttribute("dominant-baseline", "central");
		star.classList.add("md-jump");
		star.textContent = "☆";
		svg.appendChild(star);
	}
	const token = document.createElementNS(SVG_NS, "circle");
	token.setAttribute("cx", String(center));
	token.setAttribute("cy", String(center));
	token.setAttribute("r", String(cell * .42));
	token.classList.add("md-token");
	svg.appendChild(token);
	const label = document.createElementNS(SVG_NS, "text");
	label.setAttribute("x", String(center));
	label.setAttribute("text-anchor", "middle");
	label.classList.add("md-glyph");
	const chars = [...glyph];
	const fontSize = Math.min(cell * .55, cell * .78 / (chars.length * .92));
	const line = fontSize * .92;
	const startY = center - (chars.length - 1) * line / 2;
	label.setAttribute("font-size", String(fontSize));
	chars.forEach((ch, index) => {
		const span = document.createElementNS(SVG_NS, "tspan");
		span.setAttribute("x", String(center));
		span.setAttribute("y", String(startY + index * line));
		span.setAttribute("dominant-baseline", "central");
		span.textContent = ch;
		label.appendChild(span);
	});
	svg.appendChild(label);
	wrap.appendChild(svg);
	const legend = document.createElement("p");
	legend.className = "movement-legend";
	const symbols = [
		"○ step",
		"— slide",
		"☆ jump"
	];
	if (pattern.rangeCapture.length) symbols.push("orange = range capture");
	if (pattern.area > 0) symbols.push(`area ×${pattern.area}`);
	if (pattern.hook) symbols.push(`${pattern.hook} hook`);
	if (pattern.igui) symbols.push("igui");
	legend.textContent = symbols.join(" · ");
	wrap.appendChild(legend);
	return wrap;
}
/**
* Draw `piece` into `container`, skipping the work when the same piece is
* already displayed (the inspector calls this on every state change).
*/
function paintMovementDiagram(container, piece, glyph) {
	const signature = `${piece.abbrev}|${glyph}`;
	if (container.dataset["movement"] === signature) return;
	container.dataset["movement"] = signature;
	container.replaceChildren(createMovementDiagram(piece, glyph));
	container.hidden = false;
}
var pieces_default = {
	count: 301,
	pieces: [
		{
			"abbrev": "AB",
			"area": 0,
			"area_steps": 0,
			"betza": "sK",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Angry Boar",
			"promotes_to": "+FB",
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[2, 1], [6, 1]],
			"value": 1600
		},
		{
			"abbrev": "B",
			"area": 0,
			"area_steps": 0,
			"betza": "B",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Angle Mover",
			"promotes_to": "DH",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[1, 0],
				[3, 0],
				[5, 0],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "BA",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Bear",
			"promotes_to": "+FBR",
			"range_capture": [],
			"slide_directions": 10,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[3, 1],
				[4, 1],
				[5, 1],
				[6, 1],
				[7, 1],
				[1, 0],
				[5, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "BB",
			"area": 0,
			"area_steps": 0,
			"betza": "sK",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Blind Bear",
			"promotes_to": "+FSG",
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[2, 1], [6, 1]],
			"value": 1600
		},
		{
			"abbrev": "BC",
			"area": 0,
			"area_steps": 0,
			"betza": "B2fsR2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Beast Cadet",
			"promotes_to": "BO",
			"range_capture": [],
			"slide_directions": 7,
			"slides": [
				[0, 2],
				[1, 2],
				[2, 2],
				[3, 2],
				[5, 2],
				[6, 2],
				[7, 2]
			],
			"value": 2800
		},
		{
			"abbrev": "BD",
			"area": 0,
			"area_steps": 0,
			"betza": "fB3bsW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Buddhist Devil",
			"promotes_to": "+HT",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 3],
				[2, 1],
				[4, 1],
				[6, 1],
				[7, 3]
			],
			"value": 2500
		},
		{
			"abbrev": "BE",
			"area": 0,
			"area_steps": 0,
			"betza": "bWsR2fQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Bear Soldier",
			"promotes_to": "+SBR",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 2],
				[4, 1],
				[6, 2],
				[7, 0]
			],
			"value": 3e3
		},
		{
			"abbrev": "BG",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": true,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Angle General",
			"promotes_to": "+RDM",
			"range_capture": [
				1,
				3,
				5,
				7
			],
			"slide_directions": 0,
			"slides": [],
			"value": 12e3
		},
		{
			"abbrev": "BI",
			"area": 0,
			"area_steps": 0,
			"betza": "fFbsW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Blind Dog",
			"promotes_to": "VS",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 1],
				[2, 1],
				[4, 1],
				[6, 1],
				[7, 1]
			],
			"value": 1400
		},
		{
			"abbrev": "BL",
			"area": 0,
			"area_steps": 0,
			"betza": "sR2vRfrB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Blue Dragon",
			"promotes_to": "+DDR",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 2],
				[4, 0],
				[6, 2]
			],
			"value": 4e3
		},
		{
			"abbrev": "BM",
			"area": 0,
			"area_steps": 0,
			"betza": "sK",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Blind Monkey",
			"promotes_to": "+FSG",
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[2, 1], [6, 1]],
			"value": 1600
		},
		{
			"abbrev": "BN",
			"area": 0,
			"area_steps": 0,
			"betza": "fB5bWsR3fR7",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Cannon Soldier",
			"promotes_to": "+CNG",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 7],
				[1, 5],
				[2, 3],
				[4, 1],
				[6, 3],
				[7, 5]
			],
			"value": 4500
		},
		{
			"abbrev": "BO",
			"area": 0,
			"area_steps": 0,
			"betza": "B3sR2fR3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Beast Officer",
			"promotes_to": "+BBR",
			"range_capture": [],
			"slide_directions": 7,
			"slides": [
				[0, 3],
				[1, 3],
				[2, 2],
				[3, 3],
				[5, 3],
				[6, 2],
				[7, 3]
			],
			"value": 3500
		},
		{
			"abbrev": "BS",
			"area": 0,
			"area_steps": 0,
			"betza": "bWsR2fQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Boar Soldier",
			"promotes_to": "+RBO",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 2],
				[4, 1],
				[6, 2],
				[7, 0]
			],
			"value": 3e3
		},
		{
			"abbrev": "BT",
			"area": 0,
			"area_steps": 0,
			"betza": "FbWsW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Blind Tiger",
			"promotes_to": "+FSG",
			"range_capture": [],
			"slide_directions": 7,
			"slides": [
				[1, 1],
				[2, 1],
				[3, 1],
				[4, 1],
				[5, 1],
				[6, 1],
				[7, 1]
			],
			"value": 1800
		},
		{
			"abbrev": "C",
			"area": 0,
			"area_steps": 0,
			"betza": "vWfF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Copper General",
			"promotes_to": "SM",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[1, 1],
				[4, 1],
				[7, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "CA",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": true,
			"has_igui": false,
			"has_range_capture": false,
			"hook": "diagonal",
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Capricorn",
			"promotes_to": "HM",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[2, 1],
				[4, 1],
				[6, 1],
				[1, 0],
				[3, 0],
				[5, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "CC",
			"area": 0,
			"area_steps": 0,
			"betza": "fFbsW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Huai Chicken",
			"promotes_to": "+WST",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 1],
				[2, 1],
				[4, 1],
				[6, 1],
				[7, 1]
			],
			"value": 1400
		},
		{
			"abbrev": "CD",
			"area": 0,
			"area_steps": 0,
			"betza": "R2B",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Ceramic Dove",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 2],
				[1, 0],
				[2, 2],
				[3, 0],
				[4, 2],
				[5, 0],
				[6, 2],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "CE",
			"area": 0,
			"area_steps": 0,
			"betza": "sWfF3vWW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Cloud Eagle",
			"promotes_to": "+SEA",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 1],
				[1, 3],
				[2, 1],
				[4, 1],
				[6, 1],
				[7, 3]
			],
			"value": 3e3
		},
		{
			"abbrev": "CG",
			"area": 0,
			"area_steps": 0,
			"betza": "bFfR4",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Chicken General",
			"promotes_to": "+FCK",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[0, 4],
				[3, 1],
				[5, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "CH",
			"area": 0,
			"area_steps": 0,
			"betza": "sR2vQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Chariot Soldier",
			"promotes_to": "+HTK",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 2],
				[4, 0],
				[6, 2]
			],
			"value": 5e3
		},
		{
			"abbrev": "CI",
			"area": 0,
			"area_steps": 0,
			"betza": "fFsR2vR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Stone Chariot",
			"promotes_to": "+WHR",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 1],
				[2, 2],
				[4, 0],
				[6, 2],
				[7, 1]
			],
			"value": 3500
		},
		{
			"abbrev": "CK",
			"area": 0,
			"area_steps": 0,
			"betza": "sWfF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Flying Chicken",
			"promotes_to": "+RHK",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[1, 1],
				[2, 1],
				[6, 1],
				[7, 1]
			],
			"value": 1200
		},
		{
			"abbrev": "CL",
			"area": 0,
			"area_steps": 0,
			"betza": "BWbR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Cloud Dragon",
			"promotes_to": "GD",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 0],
				[2, 1],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 1],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "CM",
			"area": 0,
			"area_steps": 0,
			"betza": "vWfF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Climbing Monkey",
			"promotes_to": "VS",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[1, 1],
				[4, 1],
				[7, 1]
			],
			"value": 1500
		},
		{
			"abbrev": "CN",
			"area": 0,
			"area_steps": 0,
			"betza": "B3R",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Center Standard",
			"promotes_to": "SD",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 3],
				[2, 0],
				[3, 3],
				[4, 0],
				[5, 3],
				[6, 0],
				[7, 3]
			],
			"value": 4500
		},
		{
			"abbrev": "CO",
			"area": 0,
			"area_steps": 0,
			"betza": "B3fsR2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fowl Officer",
			"promotes_to": "+FOW",
			"range_capture": [],
			"slide_directions": 7,
			"slides": [
				[0, 2],
				[1, 3],
				[2, 2],
				[3, 3],
				[5, 3],
				[6, 2],
				[7, 3]
			],
			"value": 3e3
		},
		{
			"abbrev": "CP",
			"area": 0,
			"area_steps": 0,
			"betza": "K",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": true,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Crown Prince",
			"promotes_to": "K",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[3, 1],
				[4, 1],
				[5, 1],
				[6, 1],
				[7, 1]
			],
			"value": 5e4
		},
		{
			"abbrev": "CR",
			"area": 0,
			"area_steps": 0,
			"betza": "fB3vR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Copper Chariot",
			"promotes_to": "+CEL",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[1, 3],
				[4, 0],
				[7, 3]
			],
			"value": 3500
		},
		{
			"abbrev": "CS",
			"area": 0,
			"area_steps": 0,
			"betza": "F",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Cat Sword",
			"promotes_to": "DH",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[1, 1],
				[3, 1],
				[5, 1],
				[7, 1]
			],
			"value": 1200
		},
		{
			"abbrev": "CT",
			"area": 0,
			"area_steps": 0,
			"betza": "B3fsR3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fowl Cadet",
			"promotes_to": "CO",
			"range_capture": [],
			"slide_directions": 7,
			"slides": [
				[0, 3],
				[1, 3],
				[2, 3],
				[3, 3],
				[5, 3],
				[6, 3],
				[7, 3]
			],
			"value": 3200
		},
		{
			"abbrev": "D",
			"area": 0,
			"area_steps": 0,
			"betza": "fWfF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Dog",
			"promotes_to": "+MUG",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[0, 1],
				[1, 1],
				[7, 1]
			],
			"value": 600
		},
		{
			"abbrev": "DE",
			"area": 0,
			"area_steps": 0,
			"betza": "fsK",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Drunken Elephant",
			"promotes_to": "CP",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[6, 1],
				[7, 1]
			],
			"value": 3e3
		},
		{
			"abbrev": "DG",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 6,
			"jumps": [
				[-3, 0],
				[0, 3],
				[3, 0],
				[0, -3],
				[-3, 3],
				[-3, -3]
			],
			"name": "Roaring Dog",
			"promotes_to": "LD",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[2, 0],
				[4, 0],
				[6, 0],
				[1, 0],
				[7, 0],
				[3, 3],
				[5, 3]
			],
			"value": 5e3
		},
		{
			"abbrev": "DH",
			"area": 0,
			"area_steps": 0,
			"betza": "WB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Dragon Horse",
			"promotes_to": "HF",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 0],
				[2, 1],
				[3, 0],
				[4, 1],
				[5, 0],
				[6, 1],
				[7, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "DK",
			"area": 0,
			"area_steps": 0,
			"betza": "RF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Dragon King",
			"promotes_to": "EL",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 1],
				[2, 0],
				[3, 1],
				[4, 0],
				[5, 1],
				[6, 0],
				[7, 1]
			],
			"value": 6e3
		},
		{
			"abbrev": "DL",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Howling Dog (Left)",
			"promotes_to": "+LDG",
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[0, 0], [4, 1]],
			"value": 2500
		},
		{
			"abbrev": "DM",
			"area": 0,
			"area_steps": 0,
			"betza": "vR2sQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fire Demon",
			"promotes_to": "+FFR",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 2],
				[2, 0],
				[4, 2],
				[6, 0]
			],
			"value": 7e3
		},
		{
			"abbrev": "DO",
			"area": 0,
			"area_steps": 0,
			"betza": "R2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Donkey",
			"promotes_to": "CD",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 2],
				[2, 2],
				[4, 2],
				[6, 2]
			],
			"value": 1500
		},
		{
			"abbrev": "DR",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Howling Dog (Right)",
			"promotes_to": "+RDG",
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[0, 0], [4, 1]],
			"value": 2500
		},
		{
			"abbrev": "DS",
			"area": 0,
			"area_steps": 0,
			"betza": "WfrFbF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Dark Spirit",
			"promotes_to": "+BSP",
			"range_capture": [],
			"slide_directions": 7,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[3, 1],
				[4, 1],
				[5, 1],
				[6, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "DV",
			"area": 0,
			"area_steps": 0,
			"betza": "WflFbF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Deva",
			"promotes_to": "+KTE",
			"range_capture": [],
			"slide_directions": 7,
			"slides": [
				[0, 1],
				[2, 1],
				[3, 1],
				[4, 1],
				[5, 1],
				[6, 1],
				[7, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "EA",
			"area": 0,
			"area_steps": 0,
			"betza": "vW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Earth General",
			"promotes_to": "WE",
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[0, 1], [4, 1]],
			"value": 700
		},
		{
			"abbrev": "EB",
			"area": 0,
			"area_steps": 0,
			"betza": "R2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Enchanted Badger",
			"promotes_to": "CD",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 2],
				[2, 2],
				[4, 2],
				[6, 2]
			],
			"value": 1500
		},
		{
			"abbrev": "EC",
			"area": 0,
			"area_steps": 0,
			"betza": "WvR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Earth Chariot",
			"promotes_to": "+RBI",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 1],
				[4, 0],
				[6, 1]
			],
			"value": 3e3
		},
		{
			"abbrev": "ED",
			"area": 0,
			"area_steps": 0,
			"betza": "fFbWfR2bB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Earth Dragon",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 2],
				[1, 1],
				[3, 0],
				[4, 1],
				[5, 0],
				[7, 1]
			],
			"value": 3500
		},
		{
			"abbrev": "EG",
			"area": 0,
			"area_steps": 0,
			"betza": "B2fsW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fierce Eagle",
			"promotes_to": "EL",
			"range_capture": [],
			"slide_directions": 7,
			"slides": [
				[0, 1],
				[1, 2],
				[2, 1],
				[3, 2],
				[5, 2],
				[6, 1],
				[7, 2]
			],
			"value": 2500
		},
		{
			"abbrev": "EL",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 2,
			"jumps": [[-2, 2], [-2, -2]],
			"name": "Flying Eagle",
			"promotes_to": "+GEA",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 7e3
		},
		{
			"abbrev": "ES",
			"area": 0,
			"area_steps": 0,
			"betza": "sWvW2fF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Eastern Barbarian",
			"promotes_to": "LN",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 2],
				[1, 1],
				[2, 1],
				[4, 2],
				[6, 1],
				[7, 1]
			],
			"value": 2e3
		},
		{
			"abbrev": "EW",
			"area": 0,
			"area_steps": 0,
			"betza": "fFfsW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Evil Wolf",
			"promotes_to": "+PWO",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[6, 1],
				[7, 1]
			],
			"value": 1400
		},
		{
			"abbrev": "F",
			"area": 0,
			"area_steps": 0,
			"betza": "fFvR3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fire General",
			"promotes_to": "GG",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 3],
				[1, 1],
				[4, 3],
				[7, 1]
			],
			"value": 3500
		},
		{
			"abbrev": "FC",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 5,
			"jumps": [
				[-3, 0],
				[0, 3],
				[0, -3],
				[-3, 3],
				[-3, -3]
			],
			"name": "Flying Cat",
			"promotes_to": "R",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[4, 1],
				[3, 1],
				[5, 1]
			],
			"value": 2e3
		},
		{
			"abbrev": "FD",
			"area": 0,
			"area_steps": 0,
			"betza": "A",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 4,
			"jumps": [
				[-2, 2],
				[2, 2],
				[2, -2],
				[-2, -2]
			],
			"name": "Flying Dragon",
			"promotes_to": "DK",
			"range_capture": [],
			"slide_directions": 0,
			"slides": [],
			"value": 1500
		},
		{
			"abbrev": "FE",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": true,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 16,
			"jumps": [
				[-2, 0],
				[0, 2],
				[2, 0],
				[0, -2],
				[-2, 2],
				[2, 2],
				[2, -2],
				[-2, -2],
				[-3, 0],
				[0, 3],
				[3, 0],
				[0, -3],
				[-3, 3],
				[3, 3],
				[3, -3],
				[-3, -3]
			],
			"name": "Free Eagle",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 9e3
		},
		{
			"abbrev": "FG",
			"area": 0,
			"area_steps": 0,
			"betza": "Q2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fragrant Elephant",
			"promotes_to": "+EKI",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 2],
				[1, 2],
				[2, 2],
				[3, 2],
				[4, 2],
				[5, 2],
				[6, 2],
				[7, 2]
			],
			"value": 3500
		},
		{
			"abbrev": "FH",
			"area": 0,
			"area_steps": 0,
			"betza": "B2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Flying Horse",
			"promotes_to": "Q",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[1, 2],
				[3, 2],
				[5, 2],
				[7, 2]
			],
			"value": 2e3
		},
		{
			"abbrev": "FI",
			"area": 0,
			"area_steps": 0,
			"betza": "RbB2fB4",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fire Dragon",
			"promotes_to": "KM",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 4],
				[2, 0],
				[3, 2],
				[4, 0],
				[5, 2],
				[6, 0],
				[7, 4]
			],
			"value": 5500
		},
		{
			"abbrev": "FL",
			"area": 0,
			"area_steps": 0,
			"betza": "vK",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fierce Leopard",
			"promotes_to": "B",
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[0, 1], [4, 1]],
			"value": 1800
		},
		{
			"abbrev": "FO",
			"area": 0,
			"area_steps": 0,
			"betza": "fsR3fBbR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Forest Demon",
			"promotes_to": "+THR",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 3],
				[1, 0],
				[2, 3],
				[4, 0],
				[6, 3],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "FP",
			"area": 0,
			"area_steps": 0,
			"betza": "FsR2vRfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Pup",
			"promotes_to": "+FDG",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 2],
				[3, 1],
				[4, 0],
				[5, 1],
				[6, 2],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "FR",
			"area": 0,
			"area_steps": 0,
			"betza": "BvR5sR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Demon",
			"promotes_to": "Q",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 5],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 5],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "FS",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Flying Swallow",
			"promotes_to": "R",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[1, 0],
				[4, 1],
				[7, 0]
			],
			"value": 2e3
		},
		{
			"abbrev": "FT",
			"area": 0,
			"area_steps": 0,
			"betza": "vQsR5",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Dream-eater",
			"promotes_to": "Q",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 5],
				[4, 0],
				[6, 5]
			],
			"value": 6e3
		},
		{
			"abbrev": "FY",
			"area": 0,
			"area_steps": 0,
			"betza": "vWfF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Flying Goose",
			"promotes_to": "SW",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[1, 1],
				[4, 1],
				[7, 1]
			],
			"value": 1500
		},
		{
			"abbrev": "G",
			"area": 0,
			"area_steps": 0,
			"betza": "WfF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Gold General",
			"promotes_to": "R",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[4, 1],
				[6, 1],
				[7, 1]
			],
			"value": 3e3
		},
		{
			"abbrev": "GB",
			"area": 0,
			"area_steps": 0,
			"betza": "vW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Go-between",
			"promotes_to": "DE",
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[0, 1], [4, 1]],
			"value": 400
		},
		{
			"abbrev": "GC",
			"area": 0,
			"area_steps": 0,
			"betza": "FsR2vR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Gold Chariot",
			"promotes_to": "+PPR",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 1],
				[2, 2],
				[3, 1],
				[4, 0],
				[5, 1],
				[6, 2],
				[7, 1]
			],
			"value": 3500
		},
		{
			"abbrev": "GD",
			"area": 0,
			"area_steps": 0,
			"betza": "BvR3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Great Dragon",
			"promotes_to": "+ADR",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 3],
				[1, 0],
				[3, 0],
				[4, 3],
				[5, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "GE",
			"area": 0,
			"area_steps": 0,
			"betza": "RbB3fB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Great Standard",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 3],
				[4, 0],
				[5, 3],
				[6, 0],
				[7, 0]
			],
			"value": 5500
		},
		{
			"abbrev": "GG",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": true,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Great General",
			"promotes_to": null,
			"range_capture": [
				0,
				1,
				2,
				3,
				4,
				5,
				6,
				7
			],
			"slide_directions": 0,
			"slides": [],
			"value": 2e4
		},
		{
			"abbrev": "GL",
			"area": 0,
			"area_steps": 0,
			"betza": "fBbB2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Gold Stag",
			"promotes_to": "WH",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[1, 0],
				[3, 2],
				[5, 2],
				[7, 0]
			],
			"value": 3e3
		},
		{
			"abbrev": "GM",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 3,
			"jumps": [
				[-3, 3],
				[-3, -3],
				[-3, 0]
			],
			"name": "Great Master",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[1, 0],
				[7, 0],
				[0, 0],
				[4, 0],
				[3, 5],
				[5, 5],
				[2, 5],
				[6, 5]
			],
			"value": 7e3
		},
		{
			"abbrev": "GN",
			"area": 0,
			"area_steps": 0,
			"betza": "fB2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Wood General",
			"promotes_to": "WE",
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[1, 2], [7, 2]],
			"value": 1e3
		},
		{
			"abbrev": "GO",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Gold Bird",
			"promotes_to": "+FBI",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[3, 3],
				[5, 3],
				[0, 0],
				[4, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "GR",
			"area": 0,
			"area_steps": 0,
			"betza": "R3B",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Great Dove",
			"promotes_to": "WO",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 3],
				[1, 0],
				[2, 3],
				[3, 0],
				[4, 3],
				[5, 0],
				[6, 3],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "GS",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 2,
			"jumps": [[-2, 2], [-2, -2]],
			"name": "Great Stag",
			"promotes_to": "+FST",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[2, 0],
				[4, 0],
				[6, 0],
				[3, 2],
				[5, 2]
			],
			"value": 5e3
		},
		{
			"abbrev": "GT",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 2,
			"jumps": [[-2, 0], [2, 0]],
			"name": "Great Turtle",
			"promotes_to": "+SPT",
			"range_capture": [],
			"slide_directions": 10,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0],
				[2, 2],
				[6, 2]
			],
			"value": 6e3
		},
		{
			"abbrev": "GU",
			"area": 0,
			"area_steps": 0,
			"betza": "R3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Guardian of the Gods",
			"promotes_to": "+HT",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 3],
				[2, 3],
				[4, 3],
				[6, 3]
			],
			"value": 2500
		},
		{
			"abbrev": "H",
			"area": 0,
			"area_steps": 0,
			"betza": "fFbWfR3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Horse General",
			"promotes_to": "+FHO",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 3],
				[1, 1],
				[4, 1],
				[7, 1]
			],
			"value": 2800
		},
		{
			"abbrev": "HE",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Ram's-head Soldier",
			"promotes_to": "+TSO",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[1, 0],
				[4, 1],
				[7, 0]
			],
			"value": 2e3
		},
		{
			"abbrev": "HF",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 1,
			"jumps": [[-2, 0]],
			"name": "Horned Hawk",
			"promotes_to": "+GHK",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 7e3
		},
		{
			"abbrev": "HM",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": true,
			"has_igui": false,
			"has_range_capture": false,
			"hook": "orthogonal",
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Hook Mover",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 0],
				[4, 0],
				[6, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "HO",
			"area": 0,
			"area_steps": 0,
			"betza": "sR2vRfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Horseman",
			"promotes_to": "+CVL",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 2],
				[4, 0],
				[6, 2],
				[7, 0]
			],
			"value": 3500
		},
		{
			"abbrev": "HR",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 2,
			"jumps": [[2, 2], [2, -2]],
			"name": "Running Horse",
			"promotes_to": "FR",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[4, 1],
				[0, 0],
				[1, 0],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "HS",
			"area": 0,
			"area_steps": 0,
			"betza": "bWsR3fQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Horse Soldier",
			"promotes_to": "HR",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 3],
				[4, 1],
				[6, 3],
				[7, 0]
			],
			"value": 3500
		},
		{
			"abbrev": "I",
			"area": 0,
			"area_steps": 0,
			"betza": "fWfF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Iron General",
			"promotes_to": "WE",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[0, 1],
				[1, 1],
				[7, 1]
			],
			"value": 1e3
		},
		{
			"abbrev": "K",
			"area": 0,
			"area_steps": 0,
			"betza": "Q2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": true,
			"jump_destinations": 0,
			"jumps": [],
			"name": "King",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 2],
				[1, 2],
				[2, 2],
				[3, 2],
				[4, 2],
				[5, 2],
				[6, 2],
				[7, 2]
			],
			"value": 1e5
		},
		{
			"abbrev": "KM",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 2,
			"jumps": [[-3, 0], [3, 0]],
			"name": "Kirin Master",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[4, 0],
				[1, 0],
				[7, 0],
				[3, 0],
				[5, 0],
				[2, 3],
				[6, 3]
			],
			"value": 6e3
		},
		{
			"abbrev": "KR",
			"area": 0,
			"area_steps": 0,
			"betza": "FvWsD",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 2,
			"jumps": [[0, 2], [0, -2]],
			"name": "Kirin",
			"promotes_to": "GO",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 1],
				[1, 1],
				[3, 1],
				[4, 1],
				[5, 1],
				[7, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "L",
			"area": 0,
			"area_steps": 0,
			"betza": "fR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Incense Chariot",
			"promotes_to": "WH",
			"range_capture": [],
			"slide_directions": 1,
			"slides": [[0, 0]],
			"value": 2e3
		},
		{
			"abbrev": "LB",
			"area": 0,
			"area_steps": 0,
			"betza": "bWsR2fRfB5",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Longbow Soldier",
			"promotes_to": "+LBG",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 5],
				[2, 2],
				[4, 1],
				[6, 2],
				[7, 5]
			],
			"value": 4e3
		},
		{
			"abbrev": "LC",
			"area": 0,
			"area_steps": 0,
			"betza": "lWfRfrBblB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Left Chariot",
			"promotes_to": "+LIC",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[1, 0],
				[5, 0],
				[6, 1]
			],
			"value": 4e3
		},
		{
			"abbrev": "LD",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 8,
			"jumps": [
				[-3, 0],
				[0, 3],
				[3, 0],
				[0, -3],
				[-3, 3],
				[3, 3],
				[3, -3],
				[-3, -3]
			],
			"name": "Lion Dog",
			"promotes_to": "+GEL",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 8e3
		},
		{
			"abbrev": "LE",
			"area": 0,
			"area_steps": 0,
			"betza": "lR2rQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Left Dragon",
			"promotes_to": "VI",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[1, 0],
				[2, 0],
				[3, 0],
				[6, 2]
			],
			"value": 5e3
		},
		{
			"abbrev": "LG",
			"area": 0,
			"area_steps": 0,
			"betza": "rFvWrW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Left General",
			"promotes_to": "+LAR",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[3, 1],
				[4, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "LI",
			"area": 2,
			"area_steps": 2,
			"betza": null,
			"has_hook": false,
			"has_igui": true,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 16,
			"jumps": [
				[-2, -2],
				[-2, -1],
				[-2, 0],
				[-2, 1],
				[-2, 2],
				[-1, -2],
				[-1, 2],
				[0, -2],
				[0, 2],
				[1, -2],
				[1, 2],
				[2, -2],
				[2, -1],
				[2, 0],
				[2, 1],
				[2, 2]
			],
			"name": "Lion Hawk",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[2, 1],
				[4, 1],
				[6, 1],
				[1, 0],
				[3, 0],
				[5, 0],
				[7, 0]
			],
			"value": 9e3
		},
		{
			"abbrev": "LL",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 2,
			"jumps": [[-2, 0], [2, 0]],
			"name": "Little Turtle",
			"promotes_to": "+TRT",
			"range_capture": [],
			"slide_directions": 10,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0],
				[2, 2],
				[6, 2]
			],
			"value": 5500
		},
		{
			"abbrev": "LN",
			"area": 2,
			"area_steps": 2,
			"betza": null,
			"has_hook": false,
			"has_igui": true,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 16,
			"jumps": [
				[-2, -2],
				[-2, -1],
				[-2, 0],
				[-2, 1],
				[-2, 2],
				[-1, -2],
				[-1, 2],
				[0, -2],
				[0, 2],
				[1, -2],
				[1, 2],
				[2, -2],
				[2, -1],
				[2, 0],
				[2, 1],
				[2, 2]
			],
			"name": "Lion",
			"promotes_to": "+FFI",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[3, 1],
				[4, 1],
				[5, 1],
				[6, 1],
				[7, 1]
			],
			"value": 8e3
		},
		{
			"abbrev": "LO",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": true,
			"has_igui": false,
			"has_range_capture": false,
			"hook": "diagonal",
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Tengu",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[1, 0],
				[3, 0],
				[5, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "LP",
			"area": 0,
			"area_steps": 0,
			"betza": "bWsR2fRfB3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Leopard Soldier",
			"promotes_to": "+RLE",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 3],
				[2, 2],
				[4, 1],
				[6, 2],
				[7, 3]
			],
			"value": 3500
		},
		{
			"abbrev": "LS",
			"area": 0,
			"area_steps": 0,
			"betza": "RfB2bF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Little Standard",
			"promotes_to": "RS",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 2],
				[2, 0],
				[3, 1],
				[4, 0],
				[5, 1],
				[6, 0],
				[7, 2]
			],
			"value": 4e3
		},
		{
			"abbrev": "LT",
			"area": 0,
			"area_steps": 0,
			"betza": "FrQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Left Tiger",
			"promotes_to": "TS",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 0],
				[2, 0],
				[3, 0],
				[5, 1],
				[7, 1]
			],
			"value": 4e3
		},
		{
			"abbrev": "M",
			"area": 0,
			"area_steps": 0,
			"betza": "fB3vW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Mountain General",
			"promotes_to": "+MTA",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[1, 3],
				[4, 1],
				[7, 3]
			],
			"value": 2e3
		},
		{
			"abbrev": "MF",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 1,
			"jumps": [[-2, 0]],
			"name": "Mountain Hawk",
			"promotes_to": "HF",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[2, 0],
				[4, 0],
				[6, 0],
				[1, 0],
				[7, 0],
				[3, 2],
				[5, 2]
			],
			"value": 5500
		},
		{
			"abbrev": "MK",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfFsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Side Monkey",
			"promotes_to": "SL",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 1],
				[2, 0],
				[4, 1],
				[6, 0],
				[7, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "ML",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 1,
			"jumps": [[-2, -2]],
			"name": "Left Mountain Eagle",
			"promotes_to": "EL",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[2, 0],
				[4, 0],
				[6, 0],
				[1, 0],
				[7, 0],
				[5, 0],
				[3, 2]
			],
			"value": 6e3
		},
		{
			"abbrev": "MR",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 1,
			"jumps": [[-2, 2]],
			"name": "Right Mountain Eagle",
			"promotes_to": "EL",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[2, 0],
				[4, 0],
				[6, 0],
				[1, 0],
				[7, 0],
				[3, 0],
				[5, 2]
			],
			"value": 6e3
		},
		{
			"abbrev": "MS",
			"area": 0,
			"area_steps": 0,
			"betza": "fB3fWsR2bR4",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Mountain Stag",
			"promotes_to": "GS",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 1],
				[1, 3],
				[2, 2],
				[4, 4],
				[6, 2],
				[7, 3]
			],
			"value": 3500
		},
		{
			"abbrev": "MT",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 4,
			"jumps": [
				[-2, 0],
				[2, 0],
				[-2, 2],
				[-2, -2]
			],
			"name": "Center Master",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[4, 0],
				[1, 0],
				[7, 0],
				[2, 3],
				[6, 3],
				[3, 3],
				[5, 3]
			],
			"value": 6e3
		},
		{
			"abbrev": "N",
			"area": 0,
			"area_steps": 0,
			"betza": "ffN",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 2,
			"jumps": [[-2, 1], [-2, -1]],
			"name": "Cassia Horse",
			"promotes_to": "SL",
			"range_capture": [],
			"slide_directions": 0,
			"slides": [],
			"value": 1500
		},
		{
			"abbrev": "NB",
			"area": 0,
			"area_steps": 0,
			"betza": "vWsW2fF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Northern Barbarian",
			"promotes_to": "WO",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 2],
				[4, 1],
				[6, 2],
				[7, 1]
			],
			"value": 2e3
		},
		{
			"abbrev": "NK",
			"area": 0,
			"area_steps": 0,
			"betza": "fsK",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Neighboring King",
			"promotes_to": "SD",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[6, 1],
				[7, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "NT",
			"area": 0,
			"area_steps": 0,
			"betza": "FfW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fierce Wolf",
			"promotes_to": "+BEY",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 1],
				[1, 1],
				[3, 1],
				[5, 1],
				[7, 1]
			],
			"value": 1800
		},
		{
			"abbrev": "O",
			"area": 0,
			"area_steps": 0,
			"betza": "fFbWfR3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Ox General",
			"promotes_to": "+FOX",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 3],
				[1, 1],
				[4, 1],
				[7, 1]
			],
			"value": 2800
		},
		{
			"abbrev": "OC",
			"area": 0,
			"area_steps": 0,
			"betza": "fR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Ox Chariot",
			"promotes_to": "+POX",
			"range_capture": [],
			"slide_directions": 1,
			"slides": [[0, 0]],
			"value": 2e3
		},
		{
			"abbrev": "OK",
			"area": 0,
			"area_steps": 0,
			"betza": "B2sW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Old Kite",
			"promotes_to": "LO",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[1, 2],
				[2, 1],
				[3, 2],
				[5, 2],
				[6, 1],
				[7, 2]
			],
			"value": 2e3
		},
		{
			"abbrev": "OM",
			"area": 0,
			"area_steps": 0,
			"betza": "FbW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Old Monkey",
			"promotes_to": "+MWI",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 1],
				[3, 1],
				[4, 1],
				[5, 1],
				[7, 1]
			],
			"value": 1500
		},
		{
			"abbrev": "OR",
			"area": 0,
			"area_steps": 0,
			"betza": "fWbF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Old Rat",
			"promotes_to": "+MBI",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[0, 1],
				[3, 1],
				[5, 1]
			],
			"value": 1200
		},
		{
			"abbrev": "OS",
			"area": 0,
			"area_steps": 0,
			"betza": "bWsR3fQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Ox Soldier",
			"promotes_to": "+ROX",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 3],
				[4, 1],
				[6, 3],
				[7, 0]
			],
			"value": 3500
		},
		{
			"abbrev": "OW",
			"area": 0,
			"area_steps": 0,
			"betza": "fWbF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Swooping Owl",
			"promotes_to": "CE",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[0, 1],
				[3, 1],
				[5, 1]
			],
			"value": 1200
		},
		{
			"abbrev": "OX",
			"area": 0,
			"area_steps": 0,
			"betza": "BvR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Flying Ox",
			"promotes_to": "+FOI",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "P",
			"area": 0,
			"area_steps": 0,
			"betza": "fW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Pawn",
			"promotes_to": "G",
			"range_capture": [],
			"slide_directions": 1,
			"slides": [[0, 1]],
			"value": 500
		},
		{
			"abbrev": "PC",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": true,
			"has_igui": false,
			"has_range_capture": false,
			"hook": "diagonal",
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Peacock",
			"promotes_to": "LO",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[3, 2],
				[5, 2],
				[1, 0],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "PE",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 2,
			"jumps": [[-3, 3], [-3, -3]],
			"name": "Peng Master",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[4, 0],
				[1, 0],
				[7, 0],
				[3, 5],
				[5, 5],
				[2, 5],
				[6, 5]
			],
			"value": 7e3
		},
		{
			"abbrev": "PG",
			"area": 0,
			"area_steps": 0,
			"betza": "fFbWfR3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Pup General",
			"promotes_to": "FP",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 3],
				[1, 1],
				[4, 1],
				[7, 1]
			],
			"value": 2800
		},
		{
			"abbrev": "PH",
			"area": 0,
			"area_steps": 0,
			"betza": "WA",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 4,
			"jumps": [
				[-2, 2],
				[2, 2],
				[2, -2],
				[-2, -2]
			],
			"name": "Phoenix",
			"promotes_to": "GO",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[2, 1],
				[4, 1],
				[6, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "PI",
			"area": 0,
			"area_steps": 0,
			"betza": "bR2fB4",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Pig General",
			"promotes_to": "+FPI",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[1, 4],
				[4, 2],
				[7, 4]
			],
			"value": 2500
		},
		{
			"abbrev": "PM",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 2,
			"jumps": [[-3, 3], [-3, -3]],
			"name": "Phoenix Master",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[4, 0],
				[1, 0],
				[7, 0],
				[3, 0],
				[5, 0],
				[2, 3],
				[6, 3]
			],
			"value": 6e3
		},
		{
			"abbrev": "PR",
			"area": 0,
			"area_steps": 0,
			"betza": "B2sW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Prancing Stag",
			"promotes_to": "SQ",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[1, 2],
				[2, 1],
				[3, 2],
				[5, 2],
				[6, 1],
				[7, 2]
			],
			"value": 2e3
		},
		{
			"abbrev": "PS",
			"area": 0,
			"area_steps": 0,
			"betza": "sfW2bW1fF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Poisonous Serpent",
			"promotes_to": "HM",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 2],
				[1, 1],
				[2, 2],
				[4, 1],
				[6, 2],
				[7, 1]
			],
			"value": 1500
		},
		{
			"abbrev": "Q",
			"area": 0,
			"area_steps": 0,
			"betza": "Q",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free King",
			"promotes_to": "GG",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 1e4
		},
		{
			"abbrev": "R",
			"area": 0,
			"area_steps": 0,
			"betza": "R",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Flying Chariot",
			"promotes_to": "DK",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 0],
				[4, 0],
				[6, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "RA",
			"area": 0,
			"area_steps": 0,
			"betza": "WbsRFbB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Rain Dragon",
			"promotes_to": "GD",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 1]
			],
			"value": 4e3
		},
		{
			"abbrev": "RB",
			"area": 0,
			"area_steps": 0,
			"betza": "FsWfW2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Rushing Bird",
			"promotes_to": "FR",
			"range_capture": [],
			"slide_directions": 7,
			"slides": [
				[0, 2],
				[1, 1],
				[2, 1],
				[3, 1],
				[5, 1],
				[6, 1],
				[7, 1]
			],
			"value": 2e3
		},
		{
			"abbrev": "RC",
			"area": 0,
			"area_steps": 0,
			"betza": "rWfRflBbrB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Right Chariot",
			"promotes_to": "+RIC",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 1],
				[3, 0],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "RD",
			"area": 0,
			"area_steps": 0,
			"betza": "W",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Reclining Dragon",
			"promotes_to": "GD",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[2, 1],
				[4, 1],
				[6, 1]
			],
			"value": 1200
		},
		{
			"abbrev": "RE",
			"area": 0,
			"area_steps": 0,
			"betza": "fFbWfR3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "River General",
			"promotes_to": "+HRI",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 3],
				[1, 1],
				[4, 1],
				[7, 1]
			],
			"value": 2800
		},
		{
			"abbrev": "RG",
			"area": 0,
			"area_steps": 0,
			"betza": "lFvWlW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Right General",
			"promotes_to": "+RAR",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 1],
				[4, 1],
				[5, 1],
				[6, 1],
				[7, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "RH",
			"area": 0,
			"area_steps": 0,
			"betza": "WfBvR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Chariot",
			"promotes_to": "+CCH",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 1],
				[4, 0],
				[6, 1],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "RI",
			"area": 0,
			"area_steps": 0,
			"betza": "rR2lQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Right Dragon",
			"promotes_to": "BL",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[2, 2],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "RN",
			"area": 0,
			"area_steps": 0,
			"betza": "bR2sRfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Stag",
			"promotes_to": "+FST",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 0],
				[2, 0],
				[4, 2],
				[6, 0],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "RO",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": true,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Flying General",
			"promotes_to": "+FCR",
			"range_capture": [
				0,
				2,
				4,
				6
			],
			"slide_directions": 0,
			"slides": [],
			"value": 12e3
		},
		{
			"abbrev": "RP",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfRblB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Pup",
			"promotes_to": "+FLE",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[0, 0],
				[4, 1],
				[5, 0]
			],
			"value": 3500
		},
		{
			"abbrev": "RR",
			"area": 0,
			"area_steps": 0,
			"betza": "bKfQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Rabbit",
			"promotes_to": "TF",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[3, 1],
				[4, 1],
				[5, 1],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "RS",
			"area": 0,
			"area_steps": 0,
			"betza": "B2R",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Rear Standard",
			"promotes_to": "CN",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 2],
				[2, 0],
				[3, 2],
				[4, 0],
				[5, 2],
				[6, 0],
				[7, 2]
			],
			"value": 4e3
		},
		{
			"abbrev": "RT",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfRbrB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Tiger",
			"promotes_to": "+FTI",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[0, 0],
				[3, 0],
				[4, 1]
			],
			"value": 3500
		},
		{
			"abbrev": "RU",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfRblB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Serpent",
			"promotes_to": "+FSE",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[0, 0],
				[4, 1],
				[5, 0]
			],
			"value": 3500
		},
		{
			"abbrev": "RV",
			"area": 0,
			"area_steps": 0,
			"betza": "vR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Reverse Chariot",
			"promotes_to": "W",
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[0, 0], [4, 0]],
			"value": 2500
		},
		{
			"abbrev": "RW",
			"area": 0,
			"area_steps": 0,
			"betza": "fWfBsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Wolf",
			"promotes_to": "+FWO",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 1],
				[1, 0],
				[2, 0],
				[6, 0],
				[7, 0]
			],
			"value": 3500
		},
		{
			"abbrev": "S",
			"area": 0,
			"area_steps": 0,
			"betza": "FfW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Silver General",
			"promotes_to": "VM",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 1],
				[1, 1],
				[3, 1],
				[5, 1],
				[7, 1]
			],
			"value": 2800
		},
		{
			"abbrev": "SA",
			"area": 0,
			"area_steps": 0,
			"betza": "KsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Side Boar",
			"promotes_to": "+FBI",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 0],
				[3, 1],
				[4, 1],
				[5, 1],
				[6, 0],
				[7, 1]
			],
			"value": 3e3
		},
		{
			"abbrev": "SC",
			"area": 0,
			"area_steps": 0,
			"betza": "fB3bWsR3fR5",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Crossbow Soldier",
			"promotes_to": "+CBG",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 5],
				[1, 3],
				[2, 3],
				[4, 1],
				[6, 3],
				[7, 3]
			],
			"value": 4e3
		},
		{
			"abbrev": "SD",
			"area": 0,
			"area_steps": 0,
			"betza": "B3R",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Front Standard",
			"promotes_to": "GE",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 3],
				[2, 0],
				[3, 3],
				[4, 0],
				[5, 3],
				[6, 0],
				[7, 3]
			],
			"value": 4500
		},
		{
			"abbrev": "SE",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Sword Soldier",
			"promotes_to": "+SWG",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[1, 1],
				[4, 1],
				[7, 1]
			],
			"value": 1200
		},
		{
			"abbrev": "SF",
			"area": 0,
			"area_steps": 0,
			"betza": "FsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Side Flyer",
			"promotes_to": "SI",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[1, 1],
				[2, 0],
				[3, 1],
				[5, 1],
				[6, 0],
				[7, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "SG",
			"area": 0,
			"area_steps": 0,
			"betza": "fF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Stone General",
			"promotes_to": "WE",
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[1, 1], [7, 1]],
			"value": 800
		},
		{
			"abbrev": "SI",
			"area": 0,
			"area_steps": 0,
			"betza": "fsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Side Dragon",
			"promotes_to": "+RDR",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[0, 0],
				[2, 0],
				[6, 0]
			],
			"value": 3e3
		},
		{
			"abbrev": "SL",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfR2sR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Side Soldier",
			"promotes_to": "WB",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 2],
				[2, 0],
				[4, 1],
				[6, 0]
			],
			"value": 3e3
		},
		{
			"abbrev": "SM",
			"area": 0,
			"area_steps": 0,
			"betza": "WsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Side Mover",
			"promotes_to": "+FBI",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[2, 0],
				[4, 1],
				[6, 0]
			],
			"value": 3e3
		},
		{
			"abbrev": "SN",
			"area": 0,
			"area_steps": 0,
			"betza": "vWbF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Coiled Serpent",
			"promotes_to": "+CDR",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[3, 1],
				[4, 1],
				[5, 1]
			],
			"value": 1500
		},
		{
			"abbrev": "SO",
			"area": 0,
			"area_steps": 0,
			"betza": "WfBvR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Soldier",
			"promotes_to": "+CVL",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 1],
				[4, 0],
				[6, 1],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "SP",
			"area": 0,
			"area_steps": 0,
			"betza": "WfR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Spear Soldier",
			"promotes_to": "+SPG",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 1],
				[4, 1],
				[6, 1]
			],
			"value": 3e3
		},
		{
			"abbrev": "SQ",
			"area": 0,
			"area_steps": 0,
			"betza": "R",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Square Mover",
			"promotes_to": "+SCH",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 0],
				[4, 0],
				[6, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "SR",
			"area": 0,
			"area_steps": 0,
			"betza": "fB2bB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Silver Rabbit",
			"promotes_to": "W",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[1, 2],
				[3, 0],
				[5, 0],
				[7, 2]
			],
			"value": 3e3
		},
		{
			"abbrev": "SS",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfR3sR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Side Serpent",
			"promotes_to": "+GSH",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 3],
				[2, 0],
				[4, 1],
				[6, 0]
			],
			"value": 3500
		},
		{
			"abbrev": "ST",
			"area": 0,
			"area_steps": 0,
			"betza": "fWbF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Strutting Crow",
			"promotes_to": "+FHK",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[0, 1],
				[3, 1],
				[5, 1]
			],
			"value": 1200
		},
		{
			"abbrev": "SU",
			"area": 0,
			"area_steps": 0,
			"betza": "sWvW2fF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Southern Barbarian",
			"promotes_to": "GO",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 2],
				[1, 1],
				[2, 1],
				[4, 2],
				[6, 1],
				[7, 1]
			],
			"value": 2e3
		},
		{
			"abbrev": "SV",
			"area": 0,
			"area_steps": 0,
			"betza": "bFfB2vR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Silver Chariot",
			"promotes_to": "+GWI",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 2],
				[3, 1],
				[4, 0],
				[5, 1],
				[7, 2]
			],
			"value": 3500
		},
		{
			"abbrev": "SW",
			"area": 0,
			"area_steps": 0,
			"betza": "WsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Swallow's Wings",
			"promotes_to": "+GSW",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[2, 0],
				[4, 1],
				[6, 0]
			],
			"value": 3e3
		},
		{
			"abbrev": "SX",
			"area": 0,
			"area_steps": 0,
			"betza": "frFblFsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Side Ox",
			"promotes_to": "OX",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[1, 1],
				[2, 0],
				[5, 1],
				[6, 0]
			],
			"value": 2800
		},
		{
			"abbrev": "T",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Tile General",
			"promotes_to": "WE",
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[1, 1],
				[4, 1],
				[7, 1]
			],
			"value": 900
		},
		{
			"abbrev": "TC",
			"area": 0,
			"area_steps": 0,
			"betza": "frFblFvR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Tile Chariot",
			"promotes_to": "+RTI",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[1, 1],
				[4, 0],
				[5, 1]
			],
			"value": 3e3
		},
		{
			"abbrev": "TD",
			"area": 0,
			"area_steps": 0,
			"betza": "fB5bsW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Turtle Dove",
			"promotes_to": "GR",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 5],
				[2, 1],
				[4, 1],
				[6, 1],
				[7, 5]
			],
			"value": 3e3
		},
		{
			"abbrev": "TF",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 12,
			"jumps": [
				[-2, 0],
				[0, 2],
				[2, 0],
				[0, -2],
				[-2, 2],
				[2, 2],
				[2, -2],
				[-2, -2],
				[-3, 0],
				[0, 3],
				[3, 0],
				[0, -3]
			],
			"name": "Treacherous Fox",
			"promotes_to": "+MCR",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "TG",
			"area": 0,
			"area_steps": 0,
			"betza": "fR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fierce Tiger",
			"promotes_to": "+GTI",
			"range_capture": [],
			"slide_directions": 1,
			"slides": [[0, 0]],
			"value": 2e3
		},
		{
			"abbrev": "TS",
			"area": 0,
			"area_steps": 0,
			"betza": "KfrBblB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Turtle-snake",
			"promotes_to": "+DTU",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 0],
				[2, 1],
				[3, 1],
				[4, 1],
				[5, 0],
				[6, 1],
				[7, 1]
			],
			"value": 4e3
		},
		{
			"abbrev": "TT",
			"area": 0,
			"area_steps": 0,
			"betza": "FlQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Right Tiger",
			"promotes_to": "WT",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 1],
				[3, 1],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "VB",
			"area": 0,
			"area_steps": 0,
			"betza": "fB2fsW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fierce Bear",
			"promotes_to": "+GBR",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 1],
				[1, 2],
				[2, 1],
				[6, 1],
				[7, 2]
			],
			"value": 2e3
		},
		{
			"abbrev": "VD",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": true,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fierce Dragon",
			"promotes_to": "GD",
			"range_capture": [
				1,
				3,
				5,
				7
			],
			"slide_directions": 4,
			"slides": [
				[0, 2],
				[2, 2],
				[4, 2],
				[6, 2]
			],
			"value": 6e3
		},
		{
			"abbrev": "VE",
			"area": 0,
			"area_steps": 0,
			"betza": "bWsR2fR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Vertical Bear",
			"promotes_to": "+FBR",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 2],
				[4, 1],
				[6, 2]
			],
			"value": 3e3
		},
		{
			"abbrev": "VG",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": true,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 4,
			"jumps": [
				[-2, 0],
				[0, 2],
				[2, 0],
				[0, -2]
			],
			"name": "Vice General",
			"promotes_to": "GG",
			"range_capture": [
				1,
				3,
				5,
				7
			],
			"slide_directions": 0,
			"slides": [],
			"value": 15e3
		},
		{
			"abbrev": "VH",
			"area": 0,
			"area_steps": 0,
			"betza": "fFbWfR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Vertical Horse",
			"promotes_to": "DH",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[1, 1],
				[4, 1],
				[7, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "VI",
			"area": 0,
			"area_steps": 0,
			"betza": "KflBbrB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Vermillion Sparrow",
			"promotes_to": "+DSP",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[3, 0],
				[4, 1],
				[5, 1],
				[6, 1],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "VL",
			"area": 0,
			"area_steps": 0,
			"betza": "WfFfR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Vertical Leopard",
			"promotes_to": "+GLE",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 1],
				[2, 1],
				[4, 1],
				[6, 1],
				[7, 1]
			],
			"value": 3e3
		},
		{
			"abbrev": "VM",
			"area": 0,
			"area_steps": 0,
			"betza": "WvR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Vertical Mover",
			"promotes_to": "OX",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 1],
				[4, 0],
				[6, 1]
			],
			"value": 3e3
		},
		{
			"abbrev": "VO",
			"area": 0,
			"area_steps": 0,
			"betza": "vWfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fierce Ox",
			"promotes_to": "OX",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[1, 0],
				[4, 1],
				[7, 0]
			],
			"value": 2500
		},
		{
			"abbrev": "VP",
			"area": 0,
			"area_steps": 0,
			"betza": "bFbWfR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Vertical Pup",
			"promotes_to": "+LKI",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[3, 1],
				[4, 1],
				[5, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "VR",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfR2sR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Vertical Soldier",
			"promotes_to": "CH",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 2],
				[2, 0],
				[4, 1],
				[6, 0]
			],
			"value": 3e3
		},
		{
			"abbrev": "VS",
			"area": 0,
			"area_steps": 0,
			"betza": "FfW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fierce Stag",
			"promotes_to": "+RUB",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 1],
				[1, 1],
				[3, 1],
				[5, 1],
				[7, 1]
			],
			"value": 1800
		},
		{
			"abbrev": "VT",
			"area": 0,
			"area_steps": 0,
			"betza": "fRbR2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Vertical Tiger",
			"promotes_to": "+FTI",
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[0, 0], [4, 2]],
			"value": 2500
		},
		{
			"abbrev": "VW",
			"area": 0,
			"area_steps": 0,
			"betza": "sWbR3fR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Vertical Wolf",
			"promotes_to": "RW",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 1],
				[4, 3],
				[6, 1]
			],
			"value": 3e3
		},
		{
			"abbrev": "W",
			"area": 0,
			"area_steps": 0,
			"betza": "BbR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Whale",
			"promotes_to": "+GWH",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "WA",
			"area": 0,
			"area_steps": 0,
			"betza": "RfB2bB4",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Water Dragon",
			"promotes_to": "PM",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 2],
				[2, 0],
				[3, 4],
				[4, 0],
				[5, 4],
				[6, 0],
				[7, 2]
			],
			"value": 5500
		},
		{
			"abbrev": "WB",
			"area": 0,
			"area_steps": 0,
			"betza": "FsR2vR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Water Ox",
			"promotes_to": "+GDE",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 1],
				[2, 2],
				[3, 1],
				[4, 0],
				[5, 1],
				[6, 2],
				[7, 1]
			],
			"value": 3500
		},
		{
			"abbrev": "WC",
			"area": 0,
			"area_steps": 0,
			"betza": "flFbrFvR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Wood Chariot",
			"promotes_to": "+WST2",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[3, 1],
				[4, 0],
				[7, 1]
			],
			"value": 3e3
		},
		{
			"abbrev": "WD",
			"area": 0,
			"area_steps": 0,
			"betza": "FfBbrBsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Wind Dragon",
			"promotes_to": "+FDR",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[1, 0],
				[2, 0],
				[3, 0],
				[5, 1],
				[6, 0],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "WE",
			"area": 0,
			"area_steps": 0,
			"betza": "Q2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "White Elephant",
			"promotes_to": "+EKI",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 2],
				[1, 2],
				[2, 2],
				[3, 2],
				[4, 2],
				[5, 2],
				[6, 2],
				[7, 2]
			],
			"value": 3500
		},
		{
			"abbrev": "WF",
			"area": 0,
			"area_steps": 0,
			"betza": "flFbrFsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Side Wolf",
			"promotes_to": "+FWO",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[2, 0],
				[3, 1],
				[6, 0],
				[7, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "WG",
			"area": 0,
			"area_steps": 0,
			"betza": "fB3vW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Water General",
			"promotes_to": "VG",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[1, 3],
				[4, 1],
				[7, 3]
			],
			"value": 2e3
		},
		{
			"abbrev": "WH",
			"area": 0,
			"area_steps": 0,
			"betza": "vRfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "White Foal",
			"promotes_to": "+GFO",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[1, 0],
				[4, 0],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "WI",
			"area": 0,
			"area_steps": 0,
			"betza": "fFbR2fR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Wind Horse",
			"promotes_to": "+HHO",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[1, 1],
				[4, 2],
				[7, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "WL",
			"area": 0,
			"area_steps": 0,
			"betza": "sR2bB2vRfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Woodland Demon",
			"promotes_to": "+SPE",
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 2],
				[3, 2],
				[4, 0],
				[5, 2],
				[6, 2],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "WN",
			"area": 0,
			"area_steps": 0,
			"betza": "sfW2bW1fF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Wind General",
			"promotes_to": "+FWI",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 2],
				[1, 1],
				[2, 2],
				[4, 1],
				[6, 2],
				[7, 1]
			],
			"value": 1500
		},
		{
			"abbrev": "WO",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 4,
			"jumps": [
				[-3, 3],
				[3, 3],
				[3, -3],
				[-3, -3]
			],
			"name": "Wooden Dove",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 2],
				[2, 2],
				[4, 2],
				[6, 2],
				[1, 0],
				[3, 0],
				[5, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "WR",
			"area": 0,
			"area_steps": 0,
			"betza": "B3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Sumo Wrestler",
			"promotes_to": "+HT",
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[1, 3],
				[3, 3],
				[5, 3],
				[7, 3]
			],
			"value": 2500
		},
		{
			"abbrev": "WS",
			"area": 0,
			"area_steps": 0,
			"betza": "sWvW2fF",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Western Barbarian",
			"promotes_to": "LD",
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 2],
				[1, 1],
				[2, 1],
				[4, 2],
				[6, 1],
				[7, 1]
			],
			"value": 2e3
		},
		{
			"abbrev": "WT",
			"area": 0,
			"area_steps": 0,
			"betza": "vR2sRflB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "White Tiger",
			"promotes_to": "+DTI",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 2],
				[2, 0],
				[4, 2],
				[6, 0],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "YA",
			"area": 0,
			"area_steps": 0,
			"betza": "fFbWsR3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Nature Spirit",
			"promotes_to": "+HT",
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 1],
				[2, 3],
				[4, 1],
				[6, 3],
				[7, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "+ADR",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Ancient Dragon",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[1, 0],
				[3, 0],
				[5, 0],
				[7, 0],
				[0, 0],
				[4, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "+BBR",
			"area": 0,
			"area_steps": 0,
			"betza": "BbR2sR3fR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Beast Bird",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 3],
				[3, 0],
				[4, 2],
				[5, 0],
				[6, 3],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "+BEY",
			"area": 0,
			"area_steps": 0,
			"betza": "K",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Bear's Eyes",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[3, 1],
				[4, 1],
				[5, 1],
				[6, 1],
				[7, 1]
			],
			"value": 2e3
		},
		{
			"abbrev": "+BSP",
			"area": 2,
			"area_steps": 2,
			"betza": null,
			"has_hook": false,
			"has_igui": true,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 16,
			"jumps": [
				[-2, -2],
				[-2, -1],
				[-2, 0],
				[-2, 1],
				[-2, 2],
				[-1, -2],
				[-1, 2],
				[0, -2],
				[0, 2],
				[1, -2],
				[1, 2],
				[2, -2],
				[2, -1],
				[2, 0],
				[2, 1],
				[2, 2]
			],
			"name": "Buddhist Spirit",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 9e3
		},
		{
			"abbrev": "+CBG",
			"area": 0,
			"area_steps": 0,
			"betza": "bR2sR3fRfB5",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Crossbow General",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 5],
				[2, 3],
				[4, 2],
				[6, 3],
				[7, 5]
			],
			"value": 5e3
		},
		{
			"abbrev": "+CCH",
			"area": 0,
			"area_steps": 0,
			"betza": "WfBvR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Cannon Chariot",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 1],
				[4, 0],
				[6, 1],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "+CDR",
			"area": 0,
			"area_steps": 0,
			"betza": "vRbB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Coiled Dragon",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[3, 0],
				[4, 0],
				[5, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "+CEL",
			"area": 0,
			"area_steps": 0,
			"betza": "FvR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Copper Elephant",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 1],
				[3, 1],
				[4, 0],
				[5, 1],
				[7, 1]
			],
			"value": 4e3
		},
		{
			"abbrev": "+CNG",
			"area": 0,
			"area_steps": 0,
			"betza": "bR2sR3fQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Cannon General",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 3],
				[4, 2],
				[6, 3],
				[7, 0]
			],
			"value": 5500
		},
		{
			"abbrev": "+CVL",
			"area": 0,
			"area_steps": 0,
			"betza": "RfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Cavalier",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[4, 0],
				[6, 0],
				[7, 0]
			],
			"value": 5500
		},
		{
			"abbrev": "+DDR",
			"area": 0,
			"area_steps": 0,
			"betza": "lR2vrRfrB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Divine Dragon",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[4, 0],
				[6, 2]
			],
			"value": 5e3
		},
		{
			"abbrev": "+DSP",
			"area": 0,
			"area_steps": 0,
			"betza": "WfrFflBbB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Divine Sparrow",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[3, 0],
				[4, 1],
				[5, 0],
				[6, 1],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "+DTI",
			"area": 0,
			"area_steps": 0,
			"betza": "bR2fsRflB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Divine Tiger",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 0],
				[2, 0],
				[4, 2],
				[6, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "+DTU",
			"area": 0,
			"area_steps": 0,
			"betza": "KfrBbB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Divine Turtle",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 0],
				[2, 1],
				[3, 0],
				[4, 1],
				[5, 0],
				[6, 1],
				[7, 1]
			],
			"value": 4500
		},
		{
			"abbrev": "+EKI",
			"area": 0,
			"area_steps": 0,
			"betza": "R2B",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Elephant King",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 2],
				[1, 0],
				[2, 2],
				[3, 0],
				[4, 2],
				[5, 0],
				[6, 2],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "+FB",
			"area": 0,
			"area_steps": 0,
			"betza": "WfsRfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Boar",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[4, 1],
				[6, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "+FBR",
			"area": 0,
			"area_steps": 0,
			"betza": "WfQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Bear",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 1],
				[4, 1],
				[6, 1],
				[7, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "+FBI",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Bird",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[2, 0],
				[4, 0],
				[6, 0],
				[3, 3],
				[5, 3]
			],
			"value": 6e3
		},
		{
			"abbrev": "+FCK",
			"area": 0,
			"area_steps": 0,
			"betza": "fFsWfR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Chicken",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 0],
				[1, 1],
				[2, 1],
				[6, 1],
				[7, 1]
			],
			"value": 4e3
		},
		{
			"abbrev": "+FCR",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": true,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Flying Crocodile",
			"promotes_to": null,
			"range_capture": [
				0,
				2,
				4,
				6
			],
			"slide_directions": 4,
			"slides": [
				[3, 2],
				[5, 2],
				[1, 3],
				[7, 3]
			],
			"value": 8e3
		},
		{
			"abbrev": "+FDG",
			"area": 0,
			"area_steps": 0,
			"betza": "FsR2vRfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Dog",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 2],
				[3, 1],
				[4, 0],
				[5, 1],
				[6, 2],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "+FDR",
			"area": 0,
			"area_steps": 0,
			"betza": "BbsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Dragon",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 7,
			"slides": [
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "+FFI",
			"area": 2,
			"area_steps": 2,
			"betza": null,
			"has_hook": false,
			"has_igui": true,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 16,
			"jumps": [
				[-2, -2],
				[-2, -1],
				[-2, 0],
				[-2, 1],
				[-2, 2],
				[-1, -2],
				[-1, 2],
				[0, -2],
				[0, 2],
				[1, -2],
				[1, 2],
				[2, -2],
				[2, -1],
				[2, 0],
				[2, 1],
				[2, 2]
			],
			"name": "Furious Fiend",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 3],
				[1, 3],
				[2, 3],
				[3, 3],
				[4, 3],
				[5, 3],
				[6, 3],
				[7, 3]
			],
			"value": 1e4
		},
		{
			"abbrev": "+FFR",
			"area": 0,
			"area_steps": 0,
			"betza": "sQvR5",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Fire",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 5],
				[2, 0],
				[4, 5],
				[6, 0]
			],
			"value": 8e3
		},
		{
			"abbrev": "+FHK",
			"area": 0,
			"area_steps": 0,
			"betza": "BfW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Flying Hawk",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 1],
				[1, 0],
				[3, 0],
				[5, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "+FHO",
			"area": 0,
			"area_steps": 0,
			"betza": "fBfsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Horse",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[6, 0],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "+FLE",
			"area": 0,
			"area_steps": 0,
			"betza": "fBsbR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Leopard",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 0],
				[2, 0],
				[4, 0],
				[6, 0],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "+FOI",
			"area": 0,
			"area_steps": 0,
			"betza": "vQW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fire Ox",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 1],
				[4, 0],
				[6, 1]
			],
			"value": 6e3
		},
		{
			"abbrev": "+FOW",
			"area": 0,
			"area_steps": 0,
			"betza": "B3fsR2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fowl",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 7,
			"slides": [
				[0, 2],
				[1, 3],
				[2, 2],
				[3, 3],
				[5, 3],
				[6, 2],
				[7, 3]
			],
			"value": 3500
		},
		{
			"abbrev": "+FOX",
			"area": 0,
			"area_steps": 0,
			"betza": "fBfsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Ox",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[6, 0],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "+FPI",
			"area": 0,
			"area_steps": 0,
			"betza": "fBfsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Pig",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[6, 0],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "+FSE",
			"area": 0,
			"area_steps": 0,
			"betza": "vRbB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Serpent",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[3, 0],
				[4, 0],
				[5, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "+FSG",
			"area": 0,
			"area_steps": 0,
			"betza": "KvR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Flying Stag",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 1],
				[2, 1],
				[3, 1],
				[4, 0],
				[5, 1],
				[6, 1],
				[7, 1]
			],
			"value": 3500
		},
		{
			"abbrev": "+FST",
			"area": 0,
			"area_steps": 0,
			"betza": "Q",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Stag",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 1e4
		},
		{
			"abbrev": "+FTI",
			"area": 0,
			"area_steps": 0,
			"betza": "fRbR2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Tiger",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 2,
			"slides": [[0, 0], [4, 2]],
			"value": 4e3
		},
		{
			"abbrev": "+FWI",
			"area": 0,
			"area_steps": 0,
			"betza": "fFbR2fR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Fierce Wind",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[1, 1],
				[4, 2],
				[7, 1]
			],
			"value": 4e3
		},
		{
			"abbrev": "+FWO",
			"area": 0,
			"area_steps": 0,
			"betza": "fBfsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Free Wolf",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[6, 0],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "+GBR",
			"area": 0,
			"area_steps": 0,
			"betza": "WfQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Great Bear",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 1],
				[4, 1],
				[6, 1],
				[7, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "+GDE",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 2,
			"jumps": [[0, 3], [0, -3]],
			"name": "Great Dream-eater",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 8e3
		},
		{
			"abbrev": "+GEA",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 2,
			"jumps": [[-2, 2], [-2, -2]],
			"name": "Great Eagle",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 9e3
		},
		{
			"abbrev": "+GEL",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Great Elephant",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[1, 3],
				[7, 3],
				[0, 0],
				[2, 0],
				[4, 0],
				[6, 0]
			],
			"value": 9e3
		},
		{
			"abbrev": "+GFO",
			"area": 0,
			"area_steps": 0,
			"betza": "vRfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Great Foal",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[1, 0],
				[4, 0],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "+GHK",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 1,
			"jumps": [[-2, 0]],
			"name": "Great Hawk",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 8e3
		},
		{
			"abbrev": "+GSH",
			"area": 0,
			"area_steps": 0,
			"betza": "RbB2fB5",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Great Shark",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 5],
				[2, 0],
				[3, 2],
				[4, 0],
				[5, 2],
				[6, 0],
				[7, 5]
			],
			"value": 6e3
		},
		{
			"abbrev": "+GSW",
			"area": 0,
			"area_steps": 0,
			"betza": "R",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Gliding Swallow",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 0],
				[4, 0],
				[6, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "+GTI",
			"area": 0,
			"area_steps": 0,
			"betza": "WbsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Great Tiger",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[2, 0],
				[4, 0],
				[6, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "+GLE",
			"area": 0,
			"area_steps": 0,
			"betza": "bWsR2fRfB3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Great Leopard",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 3],
				[2, 2],
				[4, 1],
				[6, 2],
				[7, 3]
			],
			"value": 4500
		},
		{
			"abbrev": "+GWH",
			"area": 0,
			"area_steps": 0,
			"betza": "BbR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Great Whale",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[7, 0]
			],
			"value": 5500
		},
		{
			"abbrev": "+GWI",
			"area": 0,
			"area_steps": 0,
			"betza": "FsW3vWW",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Goose Wing",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 3],
				[3, 1],
				[4, 1],
				[5, 1],
				[6, 3],
				[7, 1]
			],
			"value": 3500
		},
		{
			"abbrev": "+HHO",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 4,
			"jumps": [
				[-2, 1],
				[-2, -1],
				[2, 1],
				[2, -1]
			],
			"name": "Heavenly Horse",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 1,
			"slides": [[0, 0]],
			"value": 4e3
		},
		{
			"abbrev": "+HRI",
			"area": 0,
			"area_steps": 0,
			"betza": "WsQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Huai River",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 1],
				[2, 0],
				[4, 1],
				[6, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "+HT",
			"area": 0,
			"area_steps": 0,
			"betza": "Q4",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Heavenly Tetrarch",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 4],
				[1, 4],
				[2, 4],
				[3, 4],
				[4, 4],
				[5, 4],
				[6, 4],
				[7, 4]
			],
			"value": 5e3
		},
		{
			"abbrev": "+HTK",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 8,
			"jumps": [
				[-2, 0],
				[0, 2],
				[2, 0],
				[0, -2],
				[-2, 2],
				[2, 2],
				[2, -2],
				[-2, -2]
			],
			"name": "Heavenly Tetrarch King",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 8e3
		},
		{
			"abbrev": "+KTE",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 8,
			"jumps": [
				[-3, 0],
				[0, 3],
				[3, 0],
				[0, -3],
				[-3, 3],
				[3, 3],
				[3, -3],
				[-3, -3]
			],
			"name": "King of Teachings",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 8e3
		},
		{
			"abbrev": "+LAR",
			"area": 0,
			"area_steps": 0,
			"betza": "KlQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Left Army",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[3, 1],
				[4, 1],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "+LBG",
			"area": 0,
			"area_steps": 0,
			"betza": "fBvRsR5",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Longbow General",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 5],
				[4, 0],
				[6, 5],
				[7, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "+LDG",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfRbrB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Left Dog",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[0, 0],
				[3, 0],
				[4, 1]
			],
			"value": 4e3
		},
		{
			"abbrev": "+LIC",
			"area": 0,
			"area_steps": 0,
			"betza": "lWbBfrB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Left Iron Chariot",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[1, 0],
				[3, 0],
				[5, 0],
				[6, 1]
			],
			"value": 4500
		},
		{
			"abbrev": "+LKI",
			"area": 0,
			"area_steps": 0,
			"betza": "Q5",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Leopard King",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 5],
				[1, 5],
				[2, 5],
				[3, 5],
				[4, 5],
				[5, 5],
				[6, 5],
				[7, 5]
			],
			"value": 6e3
		},
		{
			"abbrev": "+MBI",
			"area": 0,
			"area_steps": 0,
			"betza": "vRfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Mocking Bird",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[1, 0],
				[4, 0],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "+MCR",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 8,
			"jumps": [
				[-3, 0],
				[0, 3],
				[3, 0],
				[0, -3],
				[-3, 3],
				[3, 3],
				[3, -3],
				[-3, -3]
			],
			"name": "Mountain Crane",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 9e3
		},
		{
			"abbrev": "+MTA",
			"area": 0,
			"area_steps": 0,
			"betza": "BfsR5",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Mount Tai",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 7,
			"slides": [
				[0, 5],
				[1, 0],
				[2, 5],
				[3, 0],
				[5, 0],
				[6, 5],
				[7, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "+MUG",
			"area": 0,
			"area_steps": 0,
			"betza": "vRfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Multi General",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[1, 0],
				[4, 0],
				[7, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "+MWI",
			"area": 0,
			"area_steps": 0,
			"betza": "BbR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Mountain Witch",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "+POX",
			"area": 0,
			"area_steps": 0,
			"betza": "FvR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Plodding Ox",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 1],
				[3, 1],
				[4, 0],
				[5, 1],
				[7, 1]
			],
			"value": 4e3
		},
		{
			"abbrev": "+PPR",
			"area": 0,
			"area_steps": 0,
			"betza": "bB2fB3sR5vR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Playful Parrot",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 3],
				[2, 5],
				[3, 2],
				[4, 0],
				[5, 2],
				[6, 5],
				[7, 3]
			],
			"value": 6e3
		},
		{
			"abbrev": "+PWO",
			"area": 0,
			"area_steps": 0,
			"betza": "K",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Poisonous Wolf",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[3, 1],
				[4, 1],
				[5, 1],
				[6, 1],
				[7, 1]
			],
			"value": 2e3
		},
		{
			"abbrev": "+RAR",
			"area": 0,
			"area_steps": 0,
			"betza": "KrQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Right Army",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 1],
				[5, 1],
				[6, 1],
				[7, 1]
			],
			"value": 6e3
		},
		{
			"abbrev": "+RBI",
			"area": 0,
			"area_steps": 0,
			"betza": "sR2bB2vR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Reed Bird",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[2, 2],
				[3, 2],
				[4, 0],
				[5, 2],
				[6, 2]
			],
			"value": 4500
		},
		{
			"abbrev": "+RBO",
			"area": 0,
			"area_steps": 0,
			"betza": "KsR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Boar",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 0],
				[3, 1],
				[4, 1],
				[5, 1],
				[6, 0],
				[7, 1]
			],
			"value": 3500
		},
		{
			"abbrev": "+RDG",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfRblB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Right Dog",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 3,
			"slides": [
				[0, 0],
				[4, 1],
				[5, 0]
			],
			"value": 4e3
		},
		{
			"abbrev": "+RDM",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Rain Demon",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 3],
				[2, 2],
				[6, 2],
				[4, 0],
				[3, 2],
				[5, 2]
			],
			"value": 7e3
		},
		{
			"abbrev": "+RDR",
			"area": 0,
			"area_steps": 0,
			"betza": "fsQbR5",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Dragon",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[4, 5],
				[6, 0],
				[7, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "+RHK",
			"area": 0,
			"area_steps": 0,
			"betza": "fFsWfR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Raiding Hawk",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 0],
				[1, 1],
				[2, 1],
				[6, 1],
				[7, 1]
			],
			"value": 4e3
		},
		{
			"abbrev": "+RIC",
			"area": 0,
			"area_steps": 0,
			"betza": "rWbBflB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Right Iron Chariot",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[2, 1],
				[3, 0],
				[5, 0],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "+RLE",
			"area": 0,
			"area_steps": 0,
			"betza": "bR2sR3fR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Leopard",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 3],
				[4, 2],
				[6, 3]
			],
			"value": 4500
		},
		{
			"abbrev": "+ROX",
			"area": 0,
			"area_steps": 0,
			"betza": "bR2fsRfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Ox",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[4, 2],
				[6, 0],
				[7, 0]
			],
			"value": 5e3
		},
		{
			"abbrev": "+RTI",
			"area": 0,
			"area_steps": 0,
			"betza": "vRsR2",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Running Tile",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 2],
				[4, 0],
				[6, 2]
			],
			"value": 4e3
		},
		{
			"abbrev": "+RUB",
			"area": 0,
			"area_steps": 0,
			"betza": "fsK",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Rushing Boar",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[0, 1],
				[1, 1],
				[2, 1],
				[6, 1],
				[7, 1]
			],
			"value": 2500
		},
		{
			"abbrev": "+SBR",
			"area": 0,
			"area_steps": 0,
			"betza": "bR2fsQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Strong Bear",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[4, 2],
				[6, 0],
				[7, 0]
			],
			"value": 5500
		},
		{
			"abbrev": "+SCH",
			"area": 0,
			"area_steps": 0,
			"betza": "RfB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Strong Chariot",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[4, 0],
				[6, 0],
				[7, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "+SEA",
			"area": 0,
			"area_steps": 0,
			"betza": "Q",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Strong Eagle",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 1e4
		},
		{
			"abbrev": "+SPE",
			"area": 0,
			"area_steps": 0,
			"betza": "BsR5",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Stone Peng",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[1, 0],
				[2, 5],
				[3, 0],
				[5, 0],
				[6, 5],
				[7, 0]
			],
			"value": 6e3
		},
		{
			"abbrev": "+SPG",
			"area": 0,
			"area_steps": 0,
			"betza": "bR2sR3fR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Spear General",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[2, 3],
				[4, 2],
				[6, 3]
			],
			"value": 4500
		},
		{
			"abbrev": "+SPT",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 4,
			"jumps": [
				[-3, 0],
				[0, 3],
				[3, 0],
				[0, -3]
			],
			"name": "Spirit Turtle",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 8e3
		},
		{
			"abbrev": "+SWG",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfQ3",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Sword General",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 3],
				[1, 3],
				[4, 1],
				[7, 3]
			],
			"value": 3500
		},
		{
			"abbrev": "+THR",
			"area": 0,
			"area_steps": 0,
			"betza": "bsR4fQ",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Thunder Runner",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 4],
				[4, 4],
				[6, 4],
				[7, 0]
			],
			"value": 5500
		},
		{
			"abbrev": "+TRT",
			"area": 0,
			"area_steps": 0,
			"betza": null,
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 4,
			"jumps": [
				[-2, 0],
				[0, 2],
				[2, 0],
				[0, -2]
			],
			"name": "Treasure Turtle",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 8,
			"slides": [
				[0, 0],
				[1, 0],
				[2, 0],
				[3, 0],
				[4, 0],
				[5, 0],
				[6, 0],
				[7, 0]
			],
			"value": 7e3
		},
		{
			"abbrev": "+TSO",
			"area": 0,
			"area_steps": 0,
			"betza": "bWfR2fB",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Tiger Soldier",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 2],
				[1, 0],
				[4, 1],
				[7, 0]
			],
			"value": 3500
		},
		{
			"abbrev": "+WHR",
			"area": 0,
			"area_steps": 0,
			"betza": "sR2fB2vR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Walking Heron",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 6,
			"slides": [
				[0, 0],
				[1, 2],
				[2, 2],
				[4, 0],
				[6, 2],
				[7, 2]
			],
			"value": 4e3
		},
		{
			"abbrev": "+WST",
			"area": 0,
			"area_steps": 0,
			"betza": "fBsbR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Wizard Stork",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 5,
			"slides": [
				[1, 0],
				[2, 0],
				[4, 0],
				[6, 0],
				[7, 0]
			],
			"value": 4500
		},
		{
			"abbrev": "+WST2",
			"area": 0,
			"area_steps": 0,
			"betza": "fB2vR",
			"has_hook": false,
			"has_igui": false,
			"has_range_capture": false,
			"hook": null,
			"is_royal": false,
			"jump_destinations": 0,
			"jumps": [],
			"name": "Wind Snapping Turtle",
			"promotes_to": null,
			"range_capture": [],
			"slide_directions": 4,
			"slides": [
				[0, 0],
				[1, 2],
				[4, 0],
				[7, 2]
			],
			"value": 3500
		}
	]
};
// src/ui/pieces.ts
/**
* Piece database browser: renders the full piece index from the generated
* pieces database (`web/src/data/pieces.json`, the same source behind the
* WASM engine and the REST `/api/pieces` endpoint) into the sidebar panel.
*
* Ported from the GitHub Pages play page piece index
* (https://taikyoku-shogi.github.io/play): a browsable lexicon of all 301
* piece types, searchable by English name or kanji glyph, with a per-piece
* detail view that carries the movement metadata and a movement diagram.
*/
var PIECES = pieces_default;
/** Pieces that promote into a given code, used by the detail view. */
var PROMOTED_FROM = /* @__PURE__ */ new Map();
for (const piece of PIECES.pieces) {
	if (!piece.promotes_to) continue;
	const list = PROMOTED_FROM.get(piece.promotes_to) ?? [];
	list.push(piece.abbrev);
	PROMOTED_FROM.set(piece.promotes_to, list);
}
/** Kanji glyph for a piece code; promoted codes strip the leading `+` first. */
function pieceGlyph(abbrev) {
	return pieceKanji(abbrev.startsWith("+") ? abbrev.slice(1) : abbrev) || abbrev;
}
/** Human-readable label: `King (王将)`, `Angry Boar (嗔猪)`. */
function pieceLabel(piece) {
	const glyph = pieceGlyph(piece.abbrev);
	return glyph === piece.abbrev ? piece.name : `${piece.name} (${glyph})`;
}
/** Lowercase haystack over the English name, kanji glyph and code. */
function haystack(piece) {
	return `${piece.name} ${pieceGlyph(piece.abbrev)} ${piece.abbrev}`.toLowerCase();
}
/** Case-insensitive substring match over name, kanji and abbreviation. */
function filterPieces(query) {
	const needle = query.trim().toLowerCase();
	const out = [];
	for (const piece of PIECES.pieces) if (!needle || haystack(piece).includes(needle)) out.push(piece);
	return out;
}
/** Look up a single piece by engine abbreviation (including promoted codes). */
function pieceByAbbrev(abbrev) {
	return PIECES.pieces.find((piece) => piece.abbrev === abbrev);
}
/** Rebuild the searchable piece list (empty query = full index). */
function renderPieceIndex(container, query, onPick) {
	const pieces = filterPieces(query);
	container.replaceChildren();
	const status = document.createElement("p");
	status.className = "hint";
	status.textContent = pieces.length ? `${pieces.length} ${pieces.length === 1 ? "piece" : "pieces"} found.` : "No pieces found.";
	container.appendChild(status);
	const list = document.createElement("div");
	list.className = "piece-rows";
	for (const piece of pieces) {
		const button = document.createElement("button");
		button.type = "button";
		button.className = "piece-row";
		button.dataset["piece"] = piece.abbrev;
		button.textContent = pieceLabel(piece);
		button.addEventListener("click", () => onPick(piece));
		list.appendChild(button);
	}
	container.appendChild(list);
}
/** Render the selected piece's detail view, with a Back control to the list. */
function renderPieceDetail(container, piece, onBack) {
	container.replaceChildren();
	const back = document.createElement("button");
	back.type = "button";
	back.className = "pieces-back";
	back.textContent = "← Back";
	back.addEventListener("click", onBack);
	const title = document.createElement("h3");
	title.className = "piece-detail-title";
	title.textContent = `${pieceGlyph(piece.abbrev)} (${piece.name})`;
	const addRow = (label, value) => {
		const row = document.createElement("div");
		row.className = "info-row";
		const labelEl = document.createElement("span");
		labelEl.className = "label";
		labelEl.textContent = label;
		const valueEl = document.createElement("span");
		valueEl.className = "value";
		if (typeof value === "string") valueEl.textContent = value;
		else valueEl.appendChild(value);
		row.appendChild(labelEl);
		row.appendChild(valueEl);
		return row;
	};
	/** Inner button handled by the delegated listener in main.ts. */
	const pieceLink = (abbrev) => {
		const target = pieceByAbbrev(abbrev);
		const button = document.createElement("button");
		button.type = "button";
		button.className = "piece-link";
		button.dataset["piece"] = abbrev;
		button.textContent = target ? pieceGlyph(abbrev) : abbrev;
		button.title = target?.name ?? abbrev;
		return button;
	};
	const meta = document.createElement("div");
	meta.appendChild(addRow("Abbrev", `[${piece.abbrev}]`));
	meta.appendChild(addRow("Value", `value ${piece.value}`));
	meta.appendChild(addRow("Promotes to", piece.promotes_to ? pieceLink(piece.promotes_to) : "no promotion"));
	const promotedFrom = PROMOTED_FROM.get(piece.abbrev);
	if (promotedFrom?.length) {
		const links = document.createElement("span");
		promotedFrom.forEach((abbrev, index) => {
			if (index) links.append(", ");
			links.appendChild(pieceLink(abbrev));
		});
		meta.appendChild(addRow("Promoted from", links));
	}
	const tags = [];
	if (piece.slide_directions > 0) tags.push(`${piece.slide_directions} slides`);
	if (piece.jump_destinations > 0) tags.push(`${piece.jump_destinations} jumps`);
	if (piece.area_steps > 0) tags.push(`area ×${piece.area_steps}`);
	if (piece.has_hook) tags.push("hook");
	if (piece.has_range_capture) tags.push("range capture");
	if (piece.has_igui) tags.push("igui");
	const tagRow = document.createElement("div");
	tagRow.className = "piece-tags";
	tagRow.textContent = tags.join(" · ");
	const movement = document.createElement("div");
	const movementTitle = document.createElement("h4");
	movementTitle.className = "piece-movement-title";
	movementTitle.textContent = "Movement";
	movement.appendChild(movementTitle);
	const diagram = document.createElement("div");
	movement.appendChild(diagram);
	paintMovementDiagram(diagram, piece, pieceGlyph(piece.abbrev));
	container.appendChild(back);
	container.appendChild(title);
	container.appendChild(meta);
	container.appendChild(tagRow);
	container.appendChild(movement);
}
// src/ui/panel.ts
/**
* Updates the sidebar DOM panels from the game state.
*
* Everything is written with `textContent` (never HTML injection) and the
* move log/score chart are only rebuilt when their contents change.
*/
var $$1 = (id) => document.getElementById(id);
function setText(id, text) {
	const el = $$1(id);
	if (el && el.textContent !== text) el.textContent = text;
}
function setDisabled(id, disabled) {
	const el = $$1(id);
	if (el) el.setAttribute("aria-disabled", String(disabled));
}
var lastLogSignature = "";
function updatePanels(state) {
	const board = state.board;
	if (!board) return;
	setText("info-turn", sideName(board.side_to_move));
	setText("info-move", String(board.move_number));
	setText("info-black", String(board.black_pieces));
	setText("info-white", String(board.white_pieces));
	setText("info-score", formatScore(board.material_score));
	setText("info-eval", formatScore(board.eval_score));
	setText("info-progress", `${board.no_progress_plies} / ${NO_PROGRESS_DRAW_PLIES}`);
	setText("info-repetition", `${board.repetition_count} / ${board.repetition_limit}`);
	$$1("info-repetition")?.classList.toggle("danger", board.repetition_reached);
	const statusMsg = $$1("status-msg");
	if (statusMsg) {
		const fallback = board.game_result ? describeResultDetailed(board.game_result, board) : board.game_over ? "Game over" : "—";
		const message = state.message?.text ?? fallback;
		const kind = state.message?.kind ?? (board.game_over ? "success" : "info");
		statusMsg.textContent = message;
		statusMsg.className = `status-msg ${kind}`;
	}
	setText("status", `${sideName(board.side_to_move)} to move · ${board.black_pieces} vs ${board.white_pieces} pieces · move ${board.move_number}`);
	setText("busy", state.busy ? "● thinking…" : "");
	const evalBar = $$1("eval-bar");
	if (evalBar) {
		evalBar.hidden = !state.settings.showEvalBar;
		if (state.settings.showEvalBar) {
			const blackPct = evalBarShare(board.material_score);
			const black = $$1("eval-bar-black");
			const white = $$1("eval-bar-white");
			if (black) black.style.height = `${blackPct}%`;
			if (white) white.style.height = `${100 - blackPct}%`;
			evalBar.classList.toggle("flipped", state.settings.flip);
			evalBar.classList.toggle("side-left", state.settings.evalSide === "left");
			evalBar.setAttribute("aria-label", `Material balance: Black ${formatScore(board.material_score)}`);
			setText("eval-bar-label", formatScore(board.material_score));
		}
	}
	const search = state.lastSearch;
	setText("search-depth", search ? `d${search.depth}` : "—");
	setText("search-score", search ? formatScore(search.score) : "—");
	setText("search-nodes", search ? formatNodes(search.nodes) : "—");
	setText("search-time", search ? `${search.time_ms} ms` : "—");
	const engine = state.engineInfo;
	setText("engine-version", engine ? engine.version : "—");
	setText("engine-backend", engine ? engine.eval_backend : "—");
	setText("engine-hash", engine ? `${engine.hash_mb} MB` : "—");
	setText("engine-pieces", engine ? `${engine.piece_types} types` : "—");
	setText("engine-techniques", engine ? `${engine.search_techniques.length} enabled` : "—");
	updateInspector(state);
	const signature = `${board.move_log.length}:${board.move_log.at(-1) ?? ""}`;
	if (signature !== lastLogSignature) {
		lastLogSignature = signature;
		const log = $$1("move-log");
		if (log) {
			const fragment = document.createDocumentFragment();
			for (const entry of board.move_log) {
				const row = document.createElement("div");
				row.className = "entry";
				row.textContent = entry;
				fragment.appendChild(row);
			}
			if (board.move_log.length === 0) {
				const empty = document.createElement("div");
				empty.className = "entry empty";
				empty.textContent = "No moves yet";
				fragment.appendChild(empty);
			}
			log.replaceChildren(fragment);
			log.scrollTop = log.scrollHeight;
		}
	}
	drawScoreChart(board.score_history);
	updateGamesPanel(state);
	updateSearchTree(state);
	updateAnalysisPanel(state);
	updateReviewPanel(state);
	const autoBtn = $$1("btn-auto");
	if (autoBtn) {
		autoBtn.setAttribute("aria-pressed", String(state.settings.autoPlay));
		autoBtn.textContent = state.settings.autoPlay ? "Stop" : "Auto";
		autoBtn.classList.toggle("active", state.settings.autoPlay);
	}
	const kanjiBtn = $$1("btn-kanji");
	if (kanjiBtn) {
		kanjiBtn.setAttribute("aria-pressed", String(state.settings.useKanji));
		kanjiBtn.textContent = state.settings.useKanji ? "Kanji" : "English";
	}
	const flipBtn = $$1("btn-flip");
	if (flipBtn) {
		flipBtn.setAttribute("aria-pressed", String(state.settings.flip));
		flipBtn.textContent = state.settings.flip ? "Flip ↺" : "Flip";
	}
	const startBtn = $$1("btn-start");
	if (startBtn) {
		startBtn.hidden = !state.computerControlled();
		startBtn.textContent = state.settings.autoPlay ? "⏹ Stop game" : "▶ Start game";
		startBtn.setAttribute("aria-pressed", String(state.settings.autoPlay));
		startBtn.classList.toggle("active", state.settings.autoPlay);
	}
	const dragBtn = $$1("btn-drag");
	if (dragBtn) {
		dragBtn.setAttribute("aria-pressed", String(state.settings.dragMove));
		dragBtn.textContent = state.settings.dragMove ? "Drag: on" : "Drag: off";
	}
	setDisabled("btn-undo", board.move_log.length === 0);
	const analyzeBtn = $$1("btn-analyze");
	if (analyzeBtn) {
		analyzeBtn.setAttribute("aria-pressed", String(state.analysisActive));
		analyzeBtn.classList.toggle("active", state.analysisActive);
		analyzeBtn.textContent = state.analysisActive ? "Stop analysis" : "Analyze";
	}
	setDisabled("btn-ai-move", state.busy || board.game_over);
	setDisabled("btn-load", state.busy);
	const tsfen = $$1("tsfen-box");
	if (tsfen && document.activeElement !== tsfen) tsfen.value = board.tsfen;
}
function moveLabel(m) {
	const from = m.from ?? [0, 0];
	return `${from[0]},${from[1]}→${m.to[0]},${m.to[1]}`;
}
function updateGamesPanel(state) {
	setText("games-count", String(state.games.length));
	const list = $$1("games-list");
	if (!list) return;
	const filter = $$1("games-filter")?.value.trim().toLowerCase() ?? "";
	const shown = state.games.filter((g) => g.name.toLowerCase().includes(filter));
	const signature = `${shown.map((g) => g.name).join("|")}/${list.value}`;
	if (list.dataset["signature"] !== signature) {
		list.dataset["signature"] = signature;
		list.replaceChildren(...shown.map((g) => {
			const option = document.createElement("option");
			option.value = g.name;
			option.textContent = g.name;
			return option;
		}));
		if (shown.length && !shown.some((g) => g.name === list.value)) list.value = shown[0]?.name ?? "";
	}
	setDisabled("btn-games-load", !list.value || state.busy);
	setDisabled("btn-games-delete", !list.value);
}
function updateSearchTree(state) {
	const root = $$1("search-tree");
	if (!root) return;
	const scored = state.analysisRootMoves;
	const signature = scored.map((c) => `${moveLabel(c.mv)}:${c.score}`).join("|");
	if (root.dataset["signature"] === signature) return;
	root.dataset["signature"] = signature;
	if (!scored.length) {
		const hint = document.createElement("p");
		hint.className = "hint";
		hint.textContent = "No search yet.";
		root.replaceChildren(hint);
		return;
	}
	const list = document.createElement("ul");
	scored.forEach((candidate, index) => {
		const li = document.createElement("li");
		const details = document.createElement("details");
		if (index === 0) details.open = true;
		const summary = document.createElement("summary");
		summary.textContent = `${moveLabel(candidate.mv)} · `;
		const score = document.createElement("span");
		score.className = "score";
		score.textContent = String(candidate.score);
		summary.append(score);
		if (index === 0) {
			const tag = document.createElement("span");
			tag.className = "tag";
			tag.textContent = " best";
			summary.append(tag);
		}
		details.append(summary);
		const child = document.createElement("div");
		child.textContent = `depth ${state.analysisSettings.depth} · ${candidate.mv.promotion ? "promotion" : "normal"}`;
		details.append(child);
		li.append(details);
		list.append(li);
	});
	root.replaceChildren(list);
}
function updateAnalysisPanel(state) {
	setText("analysis-status", state.analysisStatus);
	setText("analysis-pv", state.analysisPv.length ? `PV: ${state.analysisPv.map((m) => {
		const from = m.from ?? [0, 0];
		return `${from[0]},${from[1]}→${m.to[0]},${m.to[1]}`;
	}).join("  ")}` : "No principal variation yet.");
	const list = $$1("analysis-candidates");
	if (list) {
		const candidates = state.analysisRootMoves;
		const wanted = candidates.map((c) => `${moveLabel(c.mv)}:${c.score}`).join("|");
		if (list.dataset["signature"] !== wanted) {
			list.dataset["signature"] = wanted;
			list.replaceChildren(...candidates.map((c, i) => {
				const li = document.createElement("li");
				if (i === 0) li.classList.add("best");
				li.textContent = `${moveLabel(c.mv)} · ${c.score}`;
				return li;
			}));
		}
	}
	setDisabled("btn-analysis-start", state.analysisActive || state.busy);
	setDisabled("btn-analysis-stop", !state.analysisActive);
}
function updateReviewPanel(state) {
	const ply = state.board?.move_log.length ?? 0;
	const total = Math.max(state.timelineLen, ply);
	setText("review-ply", `ply ${ply}/${total}`);
	const slider = $$1("review-slider");
	if (slider && document.activeElement !== slider) {
		slider.max = String(total);
		slider.value = String(ply);
	}
	const goto = $$1("review-goto");
	if (goto && document.activeElement !== goto) goto.value = String(ply);
	setDisabled("btn-review-back", ply === 0 || state.busy);
	setDisabled("btn-review-forward", state.busy);
}
function updateInspector(state) {
	const inspection = state.inspection;
	const hint = $$1("inspect-hint");
	if (!inspection) {
		setText("inspect-title", "—");
		setText("inspect-name", "Click a piece");
		setText("inspect-abbrev", "");
		setText("inspect-value", "");
		setText("inspect-promotes", "");
		setText("inspect-betza", "");
		setText("inspect-tags", "");
		setInspectorMovement(null, null);
		if (hint) hint.textContent = "Hover/click any piece to inspect its movement data.";
		drawPiecePreview(null, state.activeTheme);
		return;
	}
	const { piece, info, square } = inspection;
	drawPiecePreview(piece, state.activeTheme);
	setInspectorMovement($$1("inspect-movement"), info);
	setText("inspect-title", `(${square[0]}, ${square[1]}) · ${sideName(piece.color)}`);
	setText("inspect-name", info?.name ?? piece.name);
	setText("inspect-abbrev", `[${piece.piece}]`);
	setText("inspect-value", `value ${info?.value ?? piece.value}`);
	setText("inspect-promotes", info?.promotes_to ? `promotes to ${info.promotes_to}` : "no promotion");
	setText("inspect-betza", info?.betza ? `Betza: ${info.betza}` : "");
	const tags = [];
	if (piece.is_royal || info?.is_royal) tags.push("royal");
	if (info) {
		if (info.slide_directions > 0) tags.push(`${info.slide_directions} slides`);
		if (info.jump_destinations > 0) tags.push(`${info.jump_destinations} jumps`);
		if (info.area_steps > 0) tags.push(`area ×${info.area_steps}`);
		if (info.has_hook) tags.push("hook");
		if (info.has_range_capture) tags.push("range capture");
		if (info.has_igui) tags.push("igui");
	}
	setText("inspect-tags", tags.join(" · "));
	if (hint) hint.textContent = info ? "" : "Loading movement data…";
}
/** Movement diagram shown under the inspector metadata (hidden until loaded). */
function setInspectorMovement(container, info) {
	if (!container) return;
	if (!info) {
		container.hidden = true;
		container.replaceChildren();
		delete container.dataset["movement"];
		return;
	}
	paintMovementDiagram(container, info, pieceGlyph(info.abbrev));
}
/** Enlarged token of the inspected piece, using the same renderer as the board. */
function drawPiecePreview(piece, theme) {
	const canvas = $$1("inspect-piece");
	if (!canvas) return;
	const ctx = canvas.getContext("2d");
	if (!ctx) return;
	ctx.clearRect(0, 0, canvas.width, canvas.height);
	if (!piece) {
		ctx.fillStyle = "#888";
		ctx.font = "11px sans-serif";
		ctx.textAlign = "center";
		ctx.textBaseline = "middle";
		ctx.fillText("—", canvas.width / 2, canvas.height / 2);
		return;
	}
	const abbrev = piece.piece;
	const promoted = abbrev.startsWith("+");
	drawToken(ctx, 4, 4, canvas.width - 8, piece.color, promoted, pieceKanji(promoted ? abbrev.slice(1) : abbrev), theme.pieceStyle, theme.colors);
}
/** Click/drag the material chart to review the position at that ply. */
function bindScoreChartScrub(state) {
	const canvas = $$1("score-chart");
	if (!canvas) return;
	let dragging = false;
	const plyAt = (event) => {
		const rect = canvas.getBoundingClientRect();
		const ratio = rect.width > 0 ? (event.clientX - rect.left) / rect.width : 0;
		const last = Math.max(0, (state.board?.score_history.length ?? 1) - 1);
		return Math.round(Math.min(1, Math.max(0, ratio)) * last);
	};
	canvas.addEventListener("pointerdown", (event) => {
		dragging = true;
		canvas.setPointerCapture(event.pointerId);
	});
	canvas.addEventListener("pointerup", (event) => {
		if (!dragging) return;
		dragging = false;
		state.gotoPly(plyAt(event));
	});
	canvas.addEventListener("pointercancel", () => {
		dragging = false;
	});
}
function drawScoreChart(history) {
	const canvas = $$1("score-chart");
	if (!canvas) return;
	const dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));
	const cssWidth = canvas.clientWidth || 220;
	const cssHeight = canvas.clientHeight || 64;
	if (canvas.width !== Math.round(cssWidth * dpr) || canvas.height !== Math.round(cssHeight * dpr)) {
		canvas.width = Math.round(cssWidth * dpr);
		canvas.height = Math.round(cssHeight * dpr);
	}
	const ctx = canvas.getContext("2d");
	if (!ctx) return;
	ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
	ctx.clearRect(0, 0, cssWidth, cssHeight);
	ctx.strokeStyle = "rgba(255,255,255,0.15)";
	ctx.lineWidth = 1;
	ctx.beginPath();
	ctx.moveTo(0, cssHeight / 2);
	ctx.lineTo(cssWidth, cssHeight / 2);
	ctx.stroke();
	if (history.length === 0) return;
	const points = chartPoints(history, cssWidth, cssHeight, 4);
	ctx.strokeStyle = "#4a90d9";
	ctx.lineWidth = 1.5;
	ctx.beginPath();
	points.forEach((p, i) => {
		if (i === 0) ctx.moveTo(p.x, p.y);
		else ctx.lineTo(p.x, p.y);
	});
	ctx.stroke();
	const last = points[points.length - 1];
	if (!last) return;
	ctx.fillStyle = (history[history.length - 1] ?? 0) >= 0 ? "#5cb85c" : "#d9534f";
	ctx.beginPath();
	ctx.arc(last.x, last.y, 2.5, 0, Math.PI * 2);
	ctx.fill();
}
// package.json
var version = "6.2.0";
// src/ui/updateNotice.ts
var RELEASE_API = "https://api.github.com/repos/El-Gabo-45/taikyokushogiTei/releases/latest";
var RELEASE_PAGE = "https://github.com/El-Gabo-45/taikyokushogiTei/releases/latest";
var DISMISSED_VERSION_KEY = "taikyokushogi-dismissed-update";
function versionParts(value) {
	const match = /^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.exec(value);
	if (!match) return null;
	const parts = match.slice(1).map(Number);
	return parts.every(Number.isSafeInteger) ? parts : null;
}
function isNewerVersion(current, candidate) {
	const currentParts = versionParts(current);
	const candidateParts = versionParts(candidate);
	if (!currentParts || !candidateParts) return false;
	for (let index = 0; index < currentParts.length; index += 1) {
		const currentPart = currentParts[index];
		const candidatePart = candidateParts[index];
		if (currentPart === void 0 || candidatePart === void 0) return false;
		if (candidatePart !== currentPart) return candidatePart > currentPart;
	}
	return false;
}
async function fetchLatestVersion(fetcher) {
	const controller = new AbortController();
	const timeout = setTimeout(() => controller.abort(), 8e3);
	try {
		const response = await fetcher(RELEASE_API, {
			headers: { Accept: "application/vnd.github+json" },
			signal: controller.signal
		});
		if (!response.ok) throw new Error(`GitHub release check returned HTTP ${response.status}`);
		const release = await response.json();
		if (typeof release !== "object" || release === null || !("tag_name" in release) || typeof release.tag_name !== "string" || !versionParts(release.tag_name)) throw new Error("GitHub latest release has an invalid version tag");
		return release.tag_name;
	} finally {
		clearTimeout(timeout);
	}
}
async function findAvailableUpdate(fetcher = fetch, current = version) {
	const latestVersion = await fetchLatestVersion(fetcher);
	return isNewerVersion(current, latestVersion) ? latestVersion : null;
}
function getStorage(view) {
	try {
		return view.localStorage;
	} catch (error) {
		console.warn("Update notice preference storage is unavailable:", error);
		return null;
	}
}
async function initializeUpdateNotice(doc = document, fetcher = fetch) {
	const notice = doc.getElementById("update-notice");
	const message = doc.getElementById("update-notice-message");
	const link = doc.getElementById("update-notice-link");
	const dismiss = doc.getElementById("update-notice-dismiss");
	const view = doc.defaultView;
	if (!notice || !message || !link || !dismiss || !view) return;
	try {
		const latestVersion = await findAvailableUpdate(fetcher);
		if (!latestVersion) return;
		const storage = getStorage(view);
		let dismissedVersion = null;
		try {
			dismissedVersion = storage?.getItem(DISMISSED_VERSION_KEY) ?? null;
		} catch (error) {
			console.warn("Could not read the dismissed update version:", error);
		}
		if (dismissedVersion === latestVersion) return;
		message.textContent = `Version ${latestVersion} is available.`;
		link.href = RELEASE_PAGE;
		notice.hidden = false;
		dismiss.addEventListener("click", () => {
			notice.hidden = true;
			try {
				storage?.setItem(DISMISSED_VERSION_KEY, latestVersion);
			} catch (error) {
				console.warn("Could not save the dismissed update version:", error);
			}
		}, { once: true });
	} catch (error) {
		console.debug("Update check could not complete:", error);
	}
}
// src/main.ts
var canvas = document.getElementById("board-canvas");
var ctx = canvas.getContext("2d");
if (!ctx) throw new Error("2D canvas context is not available in this browser");
var state = new GameState();
new Controller(canvas, ctx, state, document.getElementById("board-overlay"));
bindScoreChartScrub(state);
state.subscribe(() => updatePanels(state));
/** Apply the active theme's page scheme without overriding root font size.
*  The board/piece colours are applied by the renderer via RenderOptions.theme. */
function applyTheme() {
	const scheme = state.activeTheme.scheme;
	if (scheme === "auto") document.documentElement.removeAttribute("data-theme");
	else document.documentElement.setAttribute("data-theme", scheme);
	const meta = document.querySelector("meta[name=\"theme-color\"]");
	if (meta) {
		const bg = getComputedStyle(document.documentElement).getPropertyValue("--bg").trim();
		if (bg) meta.content = bg;
	}
}
state.subscribe(applyTheme);
applyTheme();
/** One polite live region announces board changes to assistive technology. */
var lastAnnouncement = "";
state.subscribe(() => {
	const parts = [];
	if (state.message) parts.push(state.message.text);
	if (state.board) {
		parts.push(`Move ${state.board.move_number}, ${state.board.side_to_move === 0 ? "Black" : "White"} to move.`);
		if (state.selectedSq) parts.push(`Selected row ${state.selectedSq[0] + 1}, column ${state.selectedSq[1] + 1}.`);
	}
	parts.push(`Cursor row ${state.cursor[0] + 1}, column ${state.cursor[1] + 1}.`);
	const text = parts.join(" ");
	if (text !== lastAnnouncement) {
		lastAnnouncement = text;
		$("a11y-status").textContent = text;
	}
});
var $ = (id) => document.getElementById(id);
var select = (id) => $(id);
/** Start a browser download for generated text (TSFEN, JSON, PGN…). */
function downloadText(contents, filename, type) {
	const blob = new Blob([contents], { type });
	const url = URL.createObjectURL(blob);
	const link = document.createElement("a");
	link.href = url;
	link.download = filename;
	link.click();
	URL.revokeObjectURL(url);
}
function readSettingsFromControls() {
	state.settings.mode = select("mode-select").value;
	state.settings.humanColor = Number(select("color-select").value);
	state.settings.aiDepth = Number(select("ai-depth").value);
}
function syncControlsFromSettings() {
	select("mode-select").value = state.settings.mode;
	select("color-select").value = String(state.settings.humanColor);
	select("ai-depth").value = String(state.settings.aiDepth);
	const zoom = $("zoom-range");
	zoom.value = String(Math.round(state.settings.zoom * 100));
	$("zoom-label").textContent = `${Math.round(state.settings.zoom * 100)}%`;
	$("btn-eval-bar").setAttribute("aria-pressed", String(state.settings.showEvalBar));
	$("btn-legal").setAttribute("aria-pressed", String(state.settings.showLegal));
	$("btn-coords").setAttribute("aria-pressed", String(state.settings.showCoords));
	$("btn-eval-side").textContent = `Eval: ${state.settings.evalSide}`;
	select("black-controller").value = state.settings.controllers[0];
	select("white-controller").value = state.settings.controllers[1];
	$("black-depth").value = String(state.settings.controllerDepth[0]);
	$("white-depth").value = String(state.settings.controllerDepth[1]);
	syncModeControls();
}
/** Hide controls that make no sense for computer-vs-computer modes. */
function syncModeControls() {
	const computer = state.computerControlled();
	$("color-group").hidden = computer;
	$("depth-group").hidden = state.settings.mode === "random_vs_random" && !state.settings.useControllers;
	$("btn-start").hidden = !computer;
}
/** Fit the whole 36×36 board inside the available space (mobile-friendly). */
function fitBoard(persist = false) {
	const wrap = document.querySelector(".board-wrap");
	const sidebar = document.querySelector(".sidebar");
	const narrow = window.matchMedia("(max-width: 900px)").matches;
	const availW = narrow ? Math.min(window.innerWidth - 24, wrap?.clientWidth ?? Infinity) : Math.min(window.innerWidth - (sidebar?.offsetWidth ?? 310) - 40, wrap?.clientWidth ?? Infinity);
	const availH = narrow ? window.innerHeight - 120 : window.innerHeight - 40;
	const available = Math.min(availW, availH);
	state.setZoom(fitZoom(Math.max(280, available)), persist);
	const zoom = $("zoom-range");
	zoom.value = String(Math.round(state.settings.zoom * 100));
	$("zoom-label").textContent = `${Math.round(state.settings.zoom * 100)}%`;
}
var COLOR_FIELDS = [
	"boardLight",
	"boardDark",
	"bg",
	"pieceLight",
	"pieceDark",
	"pieceInk",
	"promotedInk",
	"pieceBorder",
	"coord",
	"select"
];
var colorInputId = (key) => `color-${key.replace(/[A-Z]/g, (m) => `-${m.toLowerCase()}`)}`;
/** `<input type="color">` only accepts #rrggbb; normalise saved values. */
function asColorInput(value) {
	if (/^#[0-9a-f]{6}$/i.test(value)) return value;
	const short = /^#([0-9a-f]{3})$/i.exec(value);
	if (short?.[1]) return `#${[...short[1]].map((c) => c + c).join("")}`;
	return "#000000";
}
/** Clone the active theme into a custom one before applying an edit. */
function editTheme(mutate) {
	const current = state.activeTheme;
	const isCustom = current.id.startsWith("custom-");
	state.addCustomTheme(mutate({
		...current,
		id: isCustom ? current.id : `custom-${current.id}`,
		name: isCustom ? current.name : `${current.name} (custom)`,
		colors: { ...current.colors }
	}));
	syncAppearance();
}
function syncAppearance() {
	const theme = state.activeTheme;
	const picker = select("theme-select");
	const themes = state.allThemes;
	const signature = themes.map((t) => `${t.id}:${t.name}`).join("|");
	if (picker.dataset["signature"] !== signature) {
		picker.dataset["signature"] = signature;
		picker.replaceChildren(...themes.map((t) => {
			const option = document.createElement("option");
			option.value = t.id;
			option.textContent = t.name;
			return option;
		}));
	}
	picker.value = theme.id;
	$("theme-name").textContent = theme.name;
	select("board-style-select").value = theme.boardStyle;
	select("piece-style-select").value = theme.pieceStyle;
	for (const key of COLOR_FIELDS) $(colorInputId(key)).value = asColorInput(theme.colors[key]);
	const custom = state.customThemes.some((t) => t.id === theme.id);
	const del = $("btn-theme-delete");
	del.setAttribute("aria-disabled", String(!custom));
	del.title = custom ? "Delete this imported theme" : "Only custom themes can be deleted";
}
function setThemeMessage(text) {
	$("theme-message").textContent = text;
}
function downloadTheme() {
	const theme = state.activeTheme;
	downloadText(state.exportThemeJson(), `taikyoku-theme-${theme.id}.json`, "application/json");
	setThemeMessage(`Downloaded “${theme.name}” as JSON.`);
}
async function copyTheme(text, label) {
	try {
		await navigator.clipboard.writeText(text);
		setThemeMessage(`${label} copied to clipboard.`);
	} catch {
		setThemeMessage("Clipboard blocked — select the JSON in the Load / share panel instead.");
	}
}
/** Reset and immediately start an automatic game (fixes "AI vs AI does nothing"). */
async function startComputerGame() {
	readSettingsFromControls();
	state.setAutoPlay(false);
	await state.reset();
	state.setAutoPlay(true);
	state.announce(state.settings.mode === "ai_vs_ai" ? "AI vs AI started" : "Random vs Random started", "success");
}
$("btn-new").addEventListener("click", () => {
	readSettingsFromControls();
	state.setAutoPlay(false);
	state.reset().then(syncModeControls);
});
$("btn-start").addEventListener("click", () => {
	if (state.settings.autoPlay) {
		state.setAutoPlay(false);
		state.announce("Game paused", "info");
	} else startComputerGame();
});
$("btn-undo").addEventListener("click", () => void state.undo(1));
$("btn-auto").addEventListener("click", () => {
	readSettingsFromControls();
	state.setAutoPlay(!state.settings.autoPlay);
});
$("btn-kanji").addEventListener("click", () => state.toggleKanji());
$("btn-flip").addEventListener("click", () => state.toggleFlip());
$("btn-drag").addEventListener("click", () => {
	state.setDragMove(!state.settings.dragMove);
	syncControlsFromSettings();
	state.announce(state.settings.dragMove ? "Drag to move enabled" : "Drag to move disabled — click-click still works", "info");
});
$("btn-fit").addEventListener("click", () => {
	fitBoard(true);
	state.announce("Board fitted to screen", "info");
});
$("btn-eval-bar").addEventListener("click", () => {
	state.toggleEvalBar();
	syncControlsFromSettings();
});
$("btn-legal").addEventListener("click", () => {
	state.toggleLegal();
	syncControlsFromSettings();
});
$("btn-coords").addEventListener("click", () => {
	state.toggleCoords();
	syncControlsFromSettings();
});
$("btn-theme-load").addEventListener("click", () => {
	$("theme-import-file").click();
});
$("btn-eval-side").addEventListener("click", () => {
	state.toggleEvalSide();
	syncControlsFromSettings();
});
select("black-controller").addEventListener("change", (event) => {
	state.setController(0, event.target.value);
	syncModeControls();
});
select("white-controller").addEventListener("change", (event) => {
	state.setController(1, event.target.value);
	syncModeControls();
});
$("black-depth").addEventListener("change", (event) => {
	state.setControllerDepth(0, Number(event.target.value));
});
$("white-depth").addEventListener("change", (event) => {
	state.setControllerDepth(1, Number(event.target.value));
});
select("theme-select").addEventListener("change", (event) => {
	state.setTheme(event.target.value);
	syncAppearance();
});
select("board-style-select").addEventListener("change", (event) => {
	const value = event.target.value;
	editTheme((t) => ({
		...t,
		boardStyle: value
	}));
});
select("piece-style-select").addEventListener("change", (event) => {
	const value = event.target.value;
	editTheme((t) => ({
		...t,
		pieceStyle: value
	}));
});
for (const key of COLOR_FIELDS) $(colorInputId(key)).addEventListener("input", (event) => {
	const value = event.target.value;
	editTheme((t) => ({
		...t,
		colors: {
			...t.colors,
			[key]: value
		}
	}));
});
$("btn-theme-delete").addEventListener("click", () => {
	if (state.customThemes.some((t) => t.id === state.settings.theme)) {
		const name = state.activeTheme.name;
		state.deleteCustomTheme(state.settings.theme);
		setThemeMessage(`Deleted “${name}”.`);
		syncAppearance();
	}
});
$("btn-theme-export").addEventListener("click", downloadTheme);
$("btn-theme-copy").addEventListener("click", () => void copyTheme(state.exportThemeJson(), "Theme JSON"));
$("btn-theme-template").addEventListener("click", () => void copyTheme(JSON.stringify(themeTemplate(), null, 2), "Theme template"));
$("btn-theme-reset").addEventListener("click", () => {
	state.resetTheme();
	setThemeMessage("Theme reset to Auto.");
	syncAppearance();
});
$("btn-theme-format").addEventListener("click", () => repoDialog.showModal());
$("theme-import-file").addEventListener("change", async (event) => {
	const file = event.target.files?.[0];
	if (!file) return;
	const result = state.importThemeJson(await file.text());
	setThemeMessage(result.ok ? `Loaded theme “${result.name}”.` : result.error ?? "Import failed.");
	syncAppearance();
	event.target.value = "";
});
$("btn-theme-import").addEventListener("click", () => {
	const json = $("theme-import-json").value;
	if (!json.trim()) {
		setThemeMessage("Paste theme JSON or choose a .json file first.");
		return;
	}
	const result = state.importThemeJson(json);
	setThemeMessage(result.ok ? `Loaded theme “${result.name}”.` : result.error ?? "Import failed.");
	syncAppearance();
});
state.subscribe(() => {
	syncAppearance();
	syncModeControls();
});
$("games-filter").addEventListener("input", () => updatePanels(state));
$("btn-games-save").addEventListener("click", () => {
	state.saveToLibrary($("games-name").value);
	$("games-name").value = "";
});
$("btn-games-load").addEventListener("click", () => {
	const name = $("games-list").value;
	if (name) state.loadFromLibrary(name);
});
$("btn-games-delete").addEventListener("click", () => {
	const name = $("games-list").value;
	if (name) state.deleteFromLibrary(name);
});
$("btn-analysis-start").addEventListener("click", () => state.startAnalysis());
$("btn-analysis-stop").addEventListener("click", () => state.stopAnalysis());
$("btn-analysis-restart").addEventListener("click", () => {
	state.setAnalysisSetting("depth", Number($("analysis-depth").value) || 4);
	state.setAnalysisSetting("lines", Number($("analysis-lines").value) || 3);
	state.setAnalysisSetting("cpuPercent", Number($("analysis-cpu").value) || 100);
	state.restartAnalysis();
});
$("analysis-cpu").addEventListener("input", (event) => {
	const value = Number(event.target.value);
	$("analysis-cpu-out").textContent = `${value}%`;
	state.setAnalysisSetting("cpuPercent", value);
});
$("btn-review-back").addEventListener("click", () => {
	state.analysisArrows = [];
	state.undo(1);
});
$("btn-review-forward").addEventListener("click", () => {
	state.analysisArrows = [];
	state.forward(1);
});
$("btn-review-goto").addEventListener("click", () => {
	state.analysisArrows = [];
	state.gotoPly(Number($("review-goto").value) || 0);
});
$("review-slider").addEventListener("change", (event) => {
	state.analysisArrows = [];
	state.gotoPly(Number(event.target.value));
});
var helpDialog = $("help-dialog");
var repoDialog = $("repo-dialog");
$("btn-help").addEventListener("click", () => helpDialog.showModal());
$("help-close").addEventListener("click", () => helpDialog.close());
$("btn-repo-info").addEventListener("click", () => repoDialog.showModal());
$("repo-close").addEventListener("click", () => repoDialog.close());
$("btn-analyze").addEventListener("click", () => state.toggleAnalysis());
$("btn-ai-move").addEventListener("click", () => void state.aiMove());
$("zoom-range").addEventListener("input", (event) => {
	const value = Number(event.target.value) / 100;
	state.setZoom(value);
	$("zoom-label").textContent = `${Math.round(state.settings.zoom * 100)}%`;
});
select("mode-select").addEventListener("change", () => {
	state.setUseControllers(false);
	readSettingsFromControls();
	syncModeControls();
	if (state.computerControlled()) state.announce("Two computer players: press ▶ Start game to begin.", "info");
});
select("color-select").addEventListener("change", readSettingsFromControls);
select("ai-depth").addEventListener("change", readSettingsFromControls);
var tsfenBox = $("tsfen-box");
$("btn-save").addEventListener("click", async () => {
	const saved = await state.save();
	if (saved && document.activeElement !== tsfenBox) tsfenBox.value = saved.tsfen;
});
$("btn-load").addEventListener("click", async () => {
	readSettingsFromControls();
	const tsfen = tsfenBox.value.trim();
	if (!tsfen) {
		state.announce("Paste a TSFEN string first", "error");
		return;
	}
	state.setAutoPlay(false);
	await state.load(tsfen);
});
$("btn-copy").addEventListener("click", async () => {
	try {
		await navigator.clipboard.writeText(tsfenBox.value);
		state.announce("TSFEN copied to clipboard", "success");
	} catch {
		tsfenBox.select();
		state.announce("Clipboard blocked — text selected, press Ctrl+C", "error");
	}
});
$("btn-download").addEventListener("click", () => {
	const filename = `taikyoku-move-${state.board?.move_number ?? 1}.tsfen`;
	downloadText(tsfenBox.value, filename, "text/plain");
	state.announce("TSFEN downloaded", "success");
});
function exportGame(format) {
	const board = state.board;
	if (!board) {
		state.announce("No game to export yet", "error");
		return;
	}
	const now = /* @__PURE__ */ new Date();
	const options = {
		exportedAt: now,
		engine: state.engineInfo
	};
	const contents = format === "json" ? serializeGameFile(buildGameFile(board, options)) : buildPgn(board, options);
	const type = format === "json" ? "application/json" : "application/x-chess-pgn";
	downloadText(contents, gameFileName(now, board.move_number, format), type);
	const plies = board.move_log.length;
	state.announce(`Game exported as ${format.toUpperCase()} (${plies} ${plies === 1 ? "ply" : "plies"})`, "success");
}
$("btn-export-game").addEventListener("click", () => exportGame("json"));
$("btn-export-game-pgn").addEventListener("click", () => exportGame("pgn"));
var piecesFilter = $("pieces-filter");
var piecesList = $("pieces-list");
var piecesQuery = "";
function renderPieces() {
	renderPieceIndex(piecesList, piecesQuery, (piece) => {
		renderPieceDetail(piecesList, piece, () => {
			piecesQuery = piecesFilter.value;
			renderPieces();
		});
	});
}
piecesFilter.addEventListener("input", () => {
	piecesQuery = piecesFilter.value;
	renderPieces();
});
renderPieces();
piecesList.addEventListener("click", (event) => {
	const target = event.target;
	if (!(target instanceof HTMLElement)) return;
	const abbrev = target.closest("button")?.dataset["piece"];
	if (!abbrev) return;
	const piece = pieceByAbbrev(abbrev);
	if (piece) renderPieceDetail(piecesList, piece, () => renderPieces());
});
/** Toggle the developer-tools panel (keyboard: D). */
var { toggleDevTools } = setupDiagnostics(state, $);
document.addEventListener("keydown", (event) => {
	const target = event.target;
	if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT")) return;
	if (event.ctrlKey || event.metaKey || event.altKey) return;
	switch (event.key.toLowerCase()) {
		case "n":
			readSettingsFromControls();
			state.setAutoPlay(false);
			state.reset();
			break;
		case "u":
			state.undo(1);
			break;
		case "a":
			readSettingsFromControls();
			state.setAutoPlay(!state.settings.autoPlay);
			break;
		case "k":
			state.toggleKanji();
			break;
		case "f":
			state.toggleFlip();
			break;
		case " ":
			event.preventDefault();
			state.aiMove();
			break;
		case "+":
		case "=":
			state.setZoom(Math.min(MAX_ZOOM, state.settings.zoom + .1));
			syncControlsFromSettings();
			break;
		case "-":
			state.setZoom(Math.max(MIN_ZOOM, state.settings.zoom - .1));
			syncControlsFromSettings();
			break;
		case "d":
			toggleDevTools();
			break;
		case "?": helpDialog.showModal();
	}
});
/** Pick the backend before the first state fetch, then boot the UI as usual. */
async function bootstrap() {
	const requested = new URLSearchParams(location.search).get("engine");
	const isTauri = "__TAURI_INTERNALS__" in window || location.protocol === "tauri:";
	let useWasm = requested === "wasm";
	if (isTauri && requested !== "wasm") {
		const { createTauriBackend } = await __vitePreload(async () => {
			const { createTauriBackend } = await import("./tauri-PHY78gpR.js");
			return { createTauriBackend };
		}, [], import.meta.url);
		setApiBackend(createTauriBackend());
		const badge = document.getElementById("engine-mode");
		if (badge) {
			badge.hidden = false;
			badge.textContent = "NATIVE";
		}
	} else if (requested !== "wasm" && requested !== "server") {
		const controller = new AbortController();
		const timer = window.setTimeout(() => controller.abort(), 1500);
		try {
			const response = await fetch("/api/health", { signal: controller.signal });
			const health = await response.json();
			useWasm = !response.ok || health.ok !== true;
		} catch {
			useWasm = true;
		} finally {
			window.clearTimeout(timer);
		}
	}
	if (useWasm) {
		const { createWasmBackend } = await __vitePreload(async () => {
			const { createWasmBackend } = await import("./wasm-d090g_jp.js");
			return { createWasmBackend };
		}, [], import.meta.url);
		setApiBackend(await createWasmBackend());
		const badge = document.getElementById("engine-mode");
		if (badge) {
			badge.hidden = false;
			badge.textContent = "WASM";
		}
		const netRow = document.getElementById("wasm-net-row");
		if (netRow) netRow.hidden = false;
	} else if (!isTauri || requested === "wasm") setApiBackend(null);
	syncControlsFromSettings();
	if (window.matchMedia("(max-width: 900px)").matches) fitBoard();
	let fitThrottle = 0;
	const refit = () => {
		if (!window.matchMedia("(max-width: 900px)").matches) return;
		const now = Date.now();
		if (now - fitThrottle < 150) return;
		fitThrottle = now;
		fitBoard();
	};
	window.addEventListener("resize", refit, { passive: true });
	window.addEventListener("orientationchange", refit);
	syncAppearance();
	await state.init();
	if (isTauri && requested !== "wasm") state.announce("Native Tauri engine", "success");
	else if (useWasm) state.announce("WebAssembly mode — no server required", "success");
}
initializeUpdateNotice();
bootstrap().catch((err) => {
	const status = document.getElementById("status");
	if (status) status.textContent = `⚠️ Error: ${err instanceof Error ? err.message : String(err)} — neither the Rust server nor the WASM engine could start.`;
	console.error("Failed to initialize game:", err);
});
export { statusInfoSchema as C, searchResponseSchema as S, pieceInfoSchema as _, engineInfoSchema as a, repetitionInfoSchema as b, healthInfoSchema as c, logsResponseSchema as d, moveListSchema as f, perftInfoSchema as g, newGameSchema as h, configSchema as i, historyInfoSchema as l, navigateSchema as m, ApiError as n, evalInfoSchema as o, moveResponseSchema as p, boardStateSchema as r, gpuResponseSchema as s, pieces_default as t, legalMovesSchema as u, pieceListSchema as v, undoResponseSchema as w, saveInfoSchema as x, positionInfoSchema as y };
