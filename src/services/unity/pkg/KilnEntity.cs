// Kiln level entities in Unity: triggers, kill zones, teleports, ladders, doors, moving platforms, buttons, pickups, checkpoints,
// sounds, enemy spawns and relays. KilnBuilder adds one per entity from the .kiln.json. Listen to KilnEntity.Event for your own logic.
// The player is a collider tagged "Player" or one with a CharacterController.
using System;
using System.Collections;
using System.Collections.Generic;
using UnityEngine;

namespace KilnTools
{
    public class KilnEntity : MonoBehaviour
    {
        public static event Action<string, GameObject> Event;
        public static event Action<string, float> PickedUp;
        static readonly Dictionary<string, KilnEntity> byName = new Dictionary<string, KilnEntity>();
        static Vector3? checkpoint; static Vector3? start;

        public string cls; public string entityName; public string[] targets = new string[0];
        public string[] keys = new string[0]; public string[] values = new string[0];
        public Vector3 move; public Vector3 size; public AudioClip clip;
        Vector3 home, away; bool open, fired, paused; AudioSource source;

        public string Get(string k, string d = "") { for (int i = 0; i < keys.Length; i++) if (keys[i] == k) return values[i]; return d; }
        public float Num(string k, float d) { float v; return float.TryParse(Get(k, ""), System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out v) ? v : d; }
        public bool Flag(string k, bool d) { var v = Get(k, ""); return v == "" ? d : v == "true"; }

        void Awake() { byName[entityName] = this; home = transform.localPosition; away = home + (transform.parent != null ? transform.parent.InverseTransformVector(move) : move); }
        void OnDestroy() { if (byName.TryGetValue(entityName, out var e) && e == this) byName.Remove(entityName); }
        void Start()
        {
            if (start == null) { var p = FindPlayer(); if (p != null) start = p.position; }
            if (cls == "Sound") { source = gameObject.AddComponent<AudioSource>(); source.clip = clip; source.loop = Flag("loop", true); source.volume = Mathf.Pow(10f, Num("volume", 0f) / 20f); source.spatialBlend = 1f; source.maxDistance = Num("range", 20f); if (Flag("autoplay", true) && clip != null) source.Play(); }
            if (cls == "Platform") { paused = !Flag("start", true); StartCoroutine(PlatformLoop()); }
            if (cls == "Door" && Flag("auto", true)) { var near = new GameObject("Near"); near.transform.SetParent(transform, false); var b = near.AddComponent<BoxCollider>(); b.isTrigger = true; b.size = size + new Vector3(3f, 0.5f, 3f); var r = near.AddComponent<Rigidbody>(); r.isKinematic = true; near.AddComponent<KilnNear>().door = this; }
        }
        static Transform FindPlayer() { var p = GameObject.FindWithTag("Player"); if (p != null) return p.transform; var cc = FindObjectOfType<CharacterController>(); return cc != null ? cc.transform : null; }
        static bool IsPlayer(Collider c) { return c.CompareTag("Player") || c.GetComponentInParent<CharacterController>() != null; }
        static void Place(Transform t, Vector3 at) { var cc = t.GetComponent<CharacterController>(); if (cc != null) cc.enabled = false; t.position = at; if (cc != null) cc.enabled = true; var rb = t.GetComponent<Rigidbody>(); if (rb != null) rb.velocity = Vector3.zero; }

        void OnTriggerEnter(Collider c)
        {
            if (!IsPlayer(c)) return; var pt = c.attachedRigidbody != null ? c.attachedRigidbody.transform : c.transform;
            switch (cls)
            {
                case "Trigger": if (fired && Flag("once", true)) return; fired = true; StartCoroutine(Later(Num("delay", 0f), () => { var ev = Get("event"); if (ev != "") Event?.Invoke(ev, gameObject); Fire(targets); })); break;
                case "KillZone": Place(pt, checkpoint ?? start ?? pt.position); Event?.Invoke("died", pt.gameObject); break;
                case "Teleport": foreach (var n in targets) if (byName.TryGetValue(n, out var t)) { Place(pt, t.transform.position); pt.rotation = Quaternion.Euler(0, t.transform.eulerAngles.y, 0); break; } break;
                case "Ladder": pt.SendMessage("KilnLadder", Num("speed", 3f), SendMessageOptions.DontRequireReceiver); break;
                case "Checkpoint": checkpoint = transform.position; Event?.Invoke("checkpoint", gameObject); break;
                case "Pickup": PickedUp?.Invoke(Get("item", "coin"), Num("amount", 1f)); Event?.Invoke("pickup:" + Get("item", "coin"), gameObject); SetShown(false); var r = Num("respawn", 0f); if (r > 0f) StartCoroutine(Later(r, () => SetShown(true))); break;
            }
        }
        void OnTriggerExit(Collider c) { if (cls == "Ladder" && IsPlayer(c)) (c.attachedRigidbody != null ? c.attachedRigidbody.transform : c.transform).SendMessage("KilnLadder", 0f, SendMessageOptions.DontRequireReceiver); }
        void SetShown(bool on) { foreach (var r in GetComponentsInChildren<Renderer>()) r.enabled = on; foreach (var col in GetComponents<Collider>()) col.enabled = on; }
        IEnumerator Later(float s, Action a) { if (s > 0f) yield return new WaitForSeconds(s); a(); }

        public static void Fire(string[] names) { foreach (var n in names) if (byName.TryGetValue(n, out var e)) e.Activate(); }
        public void Activate()
        {
            switch (cls)
            {
                case "Door": SetDoor(!open); break;
                case "Platform": paused = !paused; break;
                case "Sound": if (source != null) source.Play(); break;
                case "Relay": StartCoroutine(Later(Num("delay", 1f), () => Fire(targets))); break;
                case "Trigger": case "Button": Fire(targets); break;
                case "EnemySpawn": Event?.Invoke("spawn", gameObject); break;
                case "Pickup": SetShown(true); break;
                default: Event?.Invoke("activate:" + entityName, gameObject); break;
            }
        }
        public void SetDoor(bool o) { if (open == o) return; open = o; StopAllCoroutines(); StartCoroutine(Slide(o ? away : home, () => { if (o && Num("wait", 3f) >= 0f) StartCoroutine(Later(Num("wait", 3f), () => SetDoor(false))); })); }
        IEnumerator Slide(Vector3 to, Action done) { var speed = Mathf.Max(Num("speed", 2f), 0.01f); while ((transform.localPosition - to).sqrMagnitude > 1e-6f) { transform.localPosition = Vector3.MoveTowards(transform.localPosition, to, speed * Time.deltaTime); yield return null; } done?.Invoke(); }
        IEnumerator PlatformLoop() { var wait = Num("wait", 1f); while (true) { foreach (var to in new[] { away, home }) { while (paused) yield return null; yield return Slide(to, null); if (wait > 0f) yield return new WaitForSeconds(wait); } } }
        void Update()
        {
            if (cls != "Button") return;
#if ENABLE_LEGACY_INPUT_MANAGER
            if (!Input.GetKeyDown(KeyCode.E)) return;
#else
            if (UnityEngine.InputSystem.Keyboard.current == null || !UnityEngine.InputSystem.Keyboard.current.eKey.wasPressedThisFrame) return;
#endif
            var p = FindPlayer(); if (p == null || Vector3.Distance(p.position, transform.position) > Num("range", 2.5f) + size.magnitude * 0.5f) return;
            if (fired && Flag("once", false)) return; fired = true; var ev = Get("event"); if (ev != "") Event?.Invoke(ev, gameObject); Fire(targets);
        }
    }
    /// The area round an automatic door: opens it when the player comes near.
    public class KilnNear : MonoBehaviour { public KilnEntity door; void OnTriggerEnter(Collider c) { if (door != null && (c.CompareTag("Player") || c.GetComponentInParent<CharacterController>() != null)) door.SetDoor(true); } }
}
