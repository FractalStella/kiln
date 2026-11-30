// KilnUI.cs - made in Kiln UI. Unity 2022.3 or newer, UI Toolkit (built in, no packages).
// Add this component to an empty GameObject: it creates the PanelSettings and UIDocument itself and shows the first screen.
// The screens (.uxml), styles (.uss) and pictures live in Resources/KilnUI next to this file.
using System;
using UnityEngine;
using UnityEngine.SceneManagement;
using UnityEngine.UIElements;

[DisallowMultipleComponent]
public class KilnUI : MonoBehaviour
{
    /// <summary>The screens, in the order they were made in Kiln (file names in Resources/KilnUI).</summary>
    public static readonly string[] Screens = { %SCREENS% };

    [Tooltip("Screen shown first (empty = the first one)")] public string startScreen = "";
    [Tooltip("The size the menus were designed at")] public Vector2Int referenceResolution = new Vector2Int(%W%, %H%);
    [Tooltip("0 = scale with the width, 1 = with the height")] [Range(0f, 1f)] public float matchWidthOrHeight = 0.5f;
    [Tooltip("Higher draws on top of other UI panels")] public float sortingOrder = 0f;

    /// <summary>A button set to "Send signal" was pressed. The argument is the signal name.</summary>
    public event Action<string> UiAction;
    /// <summary>A slider moved or a check box changed (1 = ticked, 0 = not): element name and value.</summary>
    public event Action<string, float> ValueChanged;
    /// <summary>A screen was shown (its name).</summary>
    public event Action<string> ScreenShown;

    public string Current { get; private set; }
    public VisualElement Root => document != null ? document.rootVisualElement : null;

    PanelSettings panel;
    UIDocument document;

    void Awake()
    {
        panel = ScriptableObject.CreateInstance<PanelSettings>();
        panel.name = "KilnUI Panel";
        panel.scaleMode = PanelScaleMode.ScaleWithScreenSize;
        panel.referenceResolution = referenceResolution;
        panel.screenMatchMode = PanelScreenMatchMode.MatchWidthOrHeight;
        panel.match = matchWidthOrHeight;
        panel.sortingOrder = sortingOrder;
        var theme = Resources.Load<ThemeStyleSheet>("KilnUI/KilnTheme");
        if (theme != null) panel.themeStyleSheet = theme;

        var go = new GameObject("KilnUI Document");
        go.SetActive(false);
        go.transform.SetParent(transform, false);
        document = go.AddComponent<UIDocument>();
        document.panelSettings = panel;
        go.SetActive(true);

        if (Screens.Length > 0) Show(string.IsNullOrEmpty(startScreen) ? Screens[0] : startScreen);
    }

    void OnDestroy()
    {
        if (panel != null) Destroy(panel);
    }

    /// <summary>Show a screen by name (see Screens).</summary>
    public void Show(string screen)
    {
        var tree = Resources.Load<VisualTreeAsset>("KilnUI/" + screen);
        if (tree == null) { Debug.LogWarning("KilnUI: no screen called '" + screen + "' in Resources/KilnUI"); return; }
        var root = document.rootVisualElement;
        if (root == null) return;
        root.Clear();
        root.styleSheets.Clear();
        root.style.position = Position.Absolute;
        root.style.left = 0; root.style.top = 0; root.style.right = 0; root.style.bottom = 0;
        tree.CloneTree(root);
        var uss = Resources.Load<StyleSheet>("KilnUI/KilnUI");
        if (uss != null && !root.styleSheets.Contains(uss)) root.styleSheets.Add(uss);
        Current = screen;
        Wire(screen, root);
        if (ScreenShown != null) ScreenShown(screen);
    }

    void Wire(string screen, VisualElement root)
    {
        switch (screen)
        {
%WIRING%        }
        root.Query<Slider>().ForEach(s => s.RegisterValueChangedCallback(e => { if (ValueChanged != null) ValueChanged(s.name, e.newValue); }));
        root.Query<Toggle>().ForEach(t => t.RegisterValueChangedCallback(e => { if (ValueChanged != null) ValueChanged(t.name, e.newValue ? 1f : 0f); }));
    }

    static void Click(VisualElement root, string name, Action action)
    {
        var b = root.Q<Button>(name);
        if (b != null) b.clicked += action;
    }

    /// <summary>Set a bar, slider (0..100) or check box (above 0.5 = ticked) by its name.</summary>
    public void SetValue(string name, float value)
    {
        var e = Root != null ? Root.Q(name) : null;
        if (e is Slider s) s.value = value;
        else if (e is Toggle t) t.value = value > 0.5f;
        else if (e is ProgressBar p) p.value = value;
    }

    /// <summary>Current value of a bar, slider or check box (0 when not found).</summary>
    public float GetValue(string name)
    {
        var e = Root != null ? Root.Q(name) : null;
        if (e is Slider s) return s.value;
        if (e is Toggle t) return t.value ? 1f : 0f;
        if (e is ProgressBar p) return p.value;
        return 0f;
    }

    /// <summary>Set the text of a label or button by its name.</summary>
    public void SetText(string name, string text)
    {
        var e = Root != null ? Root.Q<TextElement>(name) : null;
        if (e != null) e.text = text;
    }

    public static void Quit()
    {
#if UNITY_EDITOR
        UnityEditor.EditorApplication.isPlaying = false;
#else
        Application.Quit();
#endif
    }
}
