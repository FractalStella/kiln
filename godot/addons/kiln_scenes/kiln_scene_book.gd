class_name KilnSceneBook
extends Resource
## A set of scenes with its menu and look, played by KilnSceneMenu and KilnScenePlayer.

@export var title := "My game"
@export var scenes: Array[KilnScene] = []

@export_group("Menu")
@export var menu_background: Texture2D
@export var menu_color := Color(0.08, 0.08, 0.1)
@export var menu_music: AudioStream

@export_group("Look")
@export var accent := Color(0.9, 0.5, 0.2)
@export var text_color := Color(0.95, 0.93, 0.9)
@export var box_color := Color(0, 0, 0, 0.7)
@export var font_size := 32
## Letters per second as a line appears; 0 shows it at once.
@export var typewriter := 40.0

@export_group("Labels")
@export var next_label := "Next"
@export var back_label := "Back"
@export var menu_label := "Menu"
@export var quit_label := "Quit"
@export var finish_label := "Finish"
@export var next_scene_label := "Next scene"
