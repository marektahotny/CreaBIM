# Elevators

## Placing an elevator {#place}

1. Pick the **Elevator** tool, next to the stair.
2. In the bar pick its kind (passenger, for a hospital bed, goods, hydraulic, for a house, vacuum in a round tube), the sides its doors are on and its shaft.
3. Click where the middle of the shaft goes. **Space** turns it a quarter first.

It stops on every storey up to the highest one with walls. The floors and roofs it passes through open for it: no shaft has to be drawn.

## Stops and half-landings {#stops}

*Elevator stops* in the *Properties* lists every storey, the highest first. The arrows are the sides of the car as they lie in the plan: a lit one has doors. With no arrow lit the elevator goes past that storey.

**Add a half-landing stop** adds a stop between two storeys, with doors on a side of its own and its height above the floor.

## Shaft, pit and headroom {#shaft}

The shaft has walls of its own, is of glass, or stands between walls you have drawn. Its clear size, the pit and the headroom are worked out from the drive and the car, for guidance: type the sizes from the maker's data sheet. *Shaft as the car needs* goes back to the size worked out.

The machine room is on the shaft, beside it at the lowest stop, or there is none.

## Car check {#check}

With the tables of STN EN 81-20 read (*Manage › Norm tables*), *Car check* in the Properties compares the car's floor with the largest one for the load, the persons with what the load and the floor allow, and the pit with the apron under the car. It also tells where the car's roof needs a railing and which glass a glass car needs. A new load or car size works out the persons again.

*Goods elevator with people* allows a hydraulic elevator a larger floor. Home and vacuum elevators are not checked.

## In drawings {#drawings}

A plan shows the shaft cut and open where the doors are, the car with a cross and the counterweight. Doors of a half-landing above the cut are drawn with a thin dash and two dots. In IFC it is an *IfcTransportElement* of the type ELEVATOR.

> **Note:** The program warns when the car, the doors and the shaft do not fit one another. It checks only what is under *Car check*, not the whole safety standard.
