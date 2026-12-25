@file:OptIn(ExperimentalMaterial3ExpressiveApi::class)

package app.boots.expressive

import android.graphics.Color
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.ButtonShapes
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.IconButtonShapes
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.ToggleButtonDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import expo.modules.kotlin.records.Field
import expo.modules.kotlin.records.Record
import expo.modules.kotlin.views.ComposableScope
import expo.modules.kotlin.views.ComposeProps
import expo.modules.kotlin.views.FunctionalComposableScope
import androidx.compose.ui.graphics.Color as ComposeColor

/**
 * The buttons of Material 3 Expressive that change their shape with a spring. @expo/ui draws the
 * same buttons with one fixed shape. They must be inside its Host, which sets the theme and motion.
 */
class ExpressiveModule : Module() {
  override fun definition() = ModuleDefinition {
    Name("BootsExpressive")

    View<MorphButtonProps>("MorphButton") {
      val onButtonPressed by Event<Unit>()
      Content { props -> MorphButton(props) { onButtonPressed(Unit) } }
    }

    View<MorphIconButtonProps>("MorphIconButton") {
      val onButtonPressed by Event<Unit>()
      Content { props -> MorphIconButton(props) { onButtonPressed(Unit) } }
    }

    View<ButtonGroupProps>("ConnectedButtons") {
      val onChoose by Event<Selected>()
      Content { props -> ConnectedButtons(props) { onChoose(Selected(it)) } }
    }

    View<NavToolbarProps>("NavToolbar") {
      val onChoose by Event<Selected>()
      val onAction by Event<Unit>()
      Content { props -> NavToolbar(props, { onChoose(Selected(it)) }) { onAction(Unit) } }
    }
  }
}

data class MorphButtonProps(
  val container: Color? = null,
  val content: Color? = null,
  val outline: Color? = null,
  val height: Double = 56.0,
  val wide: Boolean = false,
  val enabled: Boolean = true,
  /** A button that is on is square, one that is off is round. */
  val square: Boolean = false
) : ComposeProps

data class MorphIconButtonProps(
  val container: Color? = null,
  val content: Color? = null,
  val width: Double = 48.0,
  val height: Double = 48.0,
  val square: Boolean = false,
  val enabled: Boolean = true,
  val label: String = ""
) : ComposeProps

data class ButtonGroupProps(
  val selected: Int = 0,
  val container: Color? = null,
  val content: Color? = null,
  val selectedContainer: Color? = null,
  val selectedContent: Color? = null
) : ComposeProps

data class NavToolbarProps(
  val labels: List<String> = emptyList(),
  val selected: Int = 0,
  /** What the button next to the toolbar does. Without it there is no button. */
  val action: String? = null,
  val container: Color? = null,
  val content: Color? = null,
  val selectedContainer: Color? = null,
  val selectedContent: Color? = null,
  val actionContainer: Color? = null,
  val actionContent: Color? = null
) : ComposeProps

class Selected(@Field val index: Int = 0) : Record

private val Color?.compose: ComposeColor
  get() = if (this == null) ComposeColor.Unspecified else ComposeColor(toArgb())

@Composable
private fun FunctionalComposableScope.MorphButton(props: MorphButtonProps, onPress: () -> Unit) {
  val height = props.height.dp
  val round = ButtonDefaults.shapesFor(height)
  val shapes = if (props.square) {
    ButtonShapes(shape = RoundedCornerShape(height / 3.5f), pressedShape = round.pressedShape)
  } else {
    round
  }
  Button(
    onClick = onPress,
    shapes = shapes,
    enabled = props.enabled,
    colors = ButtonDefaults.buttonColors(
      containerColor = props.container.compose,
      contentColor = props.content.compose
    ),
    border = props.outline?.let { BorderStroke(1.dp, it.compose) },
    contentPadding = PaddingValues(horizontal = if (height > 48.dp) 24.dp else 18.dp, vertical = 8.dp),
    modifier = (if (props.wide) Modifier.fillMaxWidth() else Modifier).heightIn(min = height)
  ) {
    Children(ComposableScope())
  }
}

@Composable
private fun FunctionalComposableScope.MorphIconButton(props: MorphIconButtonProps, onPress: () -> Unit) {
  val pressed = IconButtonDefaults.smallPressedShape
  FilledIconButton(
    onClick = onPress,
    shapes = IconButtonShapes(
      shape = if (props.square) RoundedCornerShape(18.dp) else IconButtonDefaults.smallRoundShape,
      pressedShape = pressed
    ),
    enabled = props.enabled,
    colors = IconButtonDefaults.filledIconButtonColors(
      containerColor = props.container?.compose ?: ComposeColor.Transparent,
      contentColor = props.content.compose,
      disabledContainerColor = if (props.container == null) ComposeColor.Transparent else ComposeColor.Unspecified
    ),
    modifier = Modifier
      .size(props.width.dp, props.height.dp)
      .semantics { contentDescription = props.label }
  ) {
    Children(ComposableScope())
  }
}

/** One choice of a few. The selected button is round and the others follow the outline of the group. */
@Composable
private fun FunctionalComposableScope.ConnectedButtons(props: ButtonGroupProps, onSelect: (Int) -> Unit) {
  val last = view.childCount - 1
  Row(
    horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween),
    modifier = Modifier.fillMaxWidth().selectableGroup()
  ) {
    for (index in 0..last) {
      ToggleButton(
        checked = index == props.selected,
        onCheckedChange = { onSelect(index) },
        shapes = when (index) {
          0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
          last -> ButtonGroupDefaults.connectedTrailingButtonShapes()
          else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
        },
        colors = ToggleButtonDefaults.colors(
          containerColor = props.container?.compose ?: MaterialTheme.colorScheme.surfaceContainerHighest,
          contentColor = props.content.compose,
          checkedContainerColor = props.selectedContainer.compose,
          checkedContentColor = props.selectedContent.compose
        ),
        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 8.dp),
        modifier = Modifier
          .weight(1f)
          .heightIn(min = 48.dp)
          .semantics { role = Role.RadioButton }
      ) {
        view.Child(ComposableScope(), index)
      }
    }
  }
}

/** The main screens in a floating toolbar. The open one has a pill with its name. */
@Composable
private fun FunctionalComposableScope.NavToolbar(
  props: NavToolbarProps,
  onSelect: (Int) -> Unit,
  onAction: () -> Unit
) {
  val count = props.labels.size
  val colors = FloatingToolbarDefaults.standardFloatingToolbarColors(
    toolbarContainerColor = props.container.compose,
    toolbarContentColor = props.content.compose,
    fabContainerColor = props.actionContainer.compose,
    fabContentColor = props.actionContent.compose
  )
  // With large text the name gives way, not the other tabs.
  val tabs: @Composable (Dp) -> Unit = { room ->
    Row(
      verticalAlignment = Alignment.CenterVertically,
      modifier = Modifier.selectableGroup()
    ) {
      props.labels.forEachIndexed { index, label ->
        val open = index == props.selected
        val fill by animateColorAsState(
          if (open) props.selectedContainer.compose else props.container.compose,
          MaterialTheme.motionScheme.fastEffectsSpec()
        )
        Row(
          verticalAlignment = Alignment.CenterVertically,
          modifier = Modifier
            .height(48.dp)
            .clip(CircleShape)
            .background(fill)
            .selectable(selected = open, role = Role.Tab) { onSelect(index) }
            .semantics { contentDescription = label }
            .padding(horizontal = if (open) 12.dp else 10.dp)
        ) {
          view.Child(ComposableScope(), index)
          AnimatedVisibility(
            visible = open,
            enter = expandHorizontally(MaterialTheme.motionScheme.defaultSpatialSpec()) +
              fadeIn(MaterialTheme.motionScheme.defaultEffectsSpec()),
            exit = shrinkHorizontally(MaterialTheme.motionScheme.defaultSpatialSpec()) +
              fadeOut(MaterialTheme.motionScheme.fastEffectsSpec())
          ) {
            Box(Modifier.padding(start = 6.dp).widthIn(max = room)) { view.Child(ComposableScope(), count + index) }
          }
        }
      }
    }
  }
  BoxWithConstraints(contentAlignment = Alignment.Center, modifier = Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
    // Everything but the name: the ends of the toolbar, the tabs, the margins of the open one, and the button.
    val taken = 16.dp + 44.dp * count + 10.dp + if (props.action == null) 0.dp else 64.dp
    val room = (maxWidth - taken).coerceAtLeast(0.dp)
    if (props.action == null) {
      HorizontalFloatingToolbar(
        expanded = true,
        colors = colors,
        expandedShadowElevation = 3.dp,
        content = { tabs(room) }
      )
    } else {
      HorizontalFloatingToolbar(
        expanded = true,
        colors = colors,
        floatingActionButton = {
          FloatingToolbarDefaults.StandardFloatingActionButton(
            onClick = onAction,
            containerColor = props.actionContainer.compose,
            contentColor = props.actionContent.compose,
            modifier = Modifier.semantics { contentDescription = props.action }
          ) {
            view.Child(ComposableScope(), count * 2)
          }
        },
        content = { tabs(room) }
      )
    }
  }
}
